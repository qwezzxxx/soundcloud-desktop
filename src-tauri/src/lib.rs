mod auth_server;
mod linux_audio;
#[cfg(target_os = "linux")]
mod resume_cache;
mod discord;
#[cfg(target_os = "linux")]
mod mpris;
mod soundcloud;
mod offline;
mod multi_providers;
#[cfg(windows)]
mod mini_player;
#[cfg(all(windows, target_arch = "x86_64"))]
mod updater;
use multi_providers::MultiProviders;

use discord::{DiscordManager, DiscordPlayback};
use serde_json::Value;
use soundcloud::{AppConfig, FormattedTrack, SoundCloudClient};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use tauri::{Manager, State};

struct MainVisibilityState(AtomicBool);

impl Default for MainVisibilityState {
    fn default() -> Self {
        Self(AtomicBool::new(true))
    }
}

fn emit_main_visibility<R: tauri::Runtime, T: tauri::Emitter<R> + tauri::Manager<R>>(
    target: &T,
    visible: bool,
) {
    if let Some(vis_state) = target.try_state::<MainVisibilityState>() {
        if vis_state.0.swap(visible, Ordering::AcqRel) == visible {
            return;
        }
    }
    let _ = target.emit("main-visibility", visible);
}

pub struct AppState {
    pub sc: Arc<SoundCloudClient>,
    pub discord: DiscordManager,
}

pub(crate) fn public_config(cfg: AppConfig) -> Result<Value, String> {
    let has_token = cfg.oauth_token.as_ref().is_some_and(|token| !token.trim().is_empty());
    let mut data = serde_json::to_value(cfg).map_err(|error| error.to_string())?;
    if let Some(fields) = data.as_object_mut() {
        fields.remove("oauth_token");
        fields.insert("hasToken".to_string(), Value::Bool(has_token));
    }
    Ok(data)
}

#[cfg(test)]
mod security_tests {
    use super::*;

    #[test]
    fn webview_configuration_does_not_contain_the_oauth_token() {
        let cfg = AppConfig { oauth_token: Some("fixture-only-token".to_string()), ..AppConfig::default() };
        let exposed = public_config(cfg).unwrap();
        assert_eq!(exposed.get("hasToken"), Some(&Value::Bool(true)));
        assert!(exposed.get("oauth_token").is_none());
    }

    #[test]
    fn general_settings_cannot_replace_or_restore_oauth_credentials() {
        let directory = tempfile::tempdir().unwrap();
        let client = SoundCloudClient::new(directory.path().join("config.json"));
        let initial = AppConfig { oauth_token: Some("fixture-only-token".to_string()), ..AppConfig::default() };
        client.save_raw_config(&initial).unwrap();
        let mut settings = initial.clone();
        settings.oauth_token = Some("untrusted-value".to_string());
        client.save_config(&settings).unwrap();
        assert_eq!(client.load_config().oauth_token, initial.oauth_token);
        client.save_raw_config(&AppConfig::default()).unwrap();
        client.save_config(&initial).unwrap();
        assert_eq!(client.load_config().oauth_token, AppConfig::default().oauth_token);
    }
}

#[tauri::command]
async fn init_app(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<Value, String> {
    let sc = state.sc.clone();
    let (cfg, likes) = tokio::task::spawn_blocking(move || (sc.load_config(), sc.load_local_likes()))
        .await
        .map_err(|e| e.to_string())?;
    let profile = cfg.user_profile.clone();
    let mixed = cfg.cached_mixed.clone();
    let user = profile.clone();
    let has_token = cfg.oauth_token.as_ref().map(|t| !t.trim().is_empty()).unwrap_or(false);

    // Configure initial Discord options
    let discord_enabled = cfg.discord_rpc.unwrap_or(true);
    let show_track = cfg.discord_show_track.unwrap_or(true);
    let show_artist = cfg.discord_show_artist.unwrap_or(true);
    let show_cover = cfg.discord_show_cover.unwrap_or(true);
    let show_status = cfg.discord_show_status.unwrap_or(true);
    let discord_client_id = cfg.discord_client_id.clone().unwrap_or_default();

    state.discord.set_options(
        discord_enabled,
        show_track,
        show_artist,
        show_cover,
        show_status,
        discord_client_id,
    );

    // Background update without blocking startup
    if has_token {
        let sc_clone = state.sc.clone();
        let app_handle = app.clone();
        tokio::spawn(async move {
            let _ = sc_clone.get_profile().await;
            use tauri::Emitter;
            match sc_clone.get_liked_tracks(0).await {
                Ok(fetched) => { let _ = app_handle.emit("likes_updated", &fetched); }
                Err(reason) => { let _ = app_handle.emit("likes_sync_error", &reason); }
            }
            let _ = sc_clone.get_mixed_selections().await;
            trim_rust_heap();
        });
    }

    #[cfg(target_os = "linux")]
    let resume_audio = resume_cache::lookup(&app, &cfg);
    #[cfg(not(target_os = "linux"))]
    let resume_audio = Value::Null;
    Ok(serde_json::json!({
        "resumeAudio": resume_audio,
        "config": public_config(cfg)?,
        "likes": likes,
        "user": user,
        "profile": profile,
        "hasToken": has_token,
        "mixed": mixed
    }))
}

#[tauri::command]
async fn get_local_likes(state: State<'_, AppState>) -> Result<Vec<FormattedTrack>, String> {
    let sc = state.sc.clone();
    tokio::task::spawn_blocking(move || sc.load_local_likes())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_config(state: State<'_, AppState>) -> Result<Value, String> {
    public_config(state.sc.load_config())
}

#[tauri::command]
async fn login_account(
    identifier: String,
    token: Option<String>,
    state: State<'_, AppState>,
) -> Result<Value, String> {
    state.sc.login_account(identifier, token).await
}

#[tauri::command]
async fn logout(state: State<'_, AppState>) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    resume_cache::cancel();
    state.sc.logout()?;
    state.discord.clear_activity();
    Ok(())
}

#[tauri::command]
fn cache_active_audio(app: tauri::AppHandle, slot: usize, track: Value) {
    #[cfg(target_os = "linux")]
    resume_cache::start(&app, &app.state::<AppState>().sc.load_config(), slot, &track);
    #[cfg(not(target_os = "linux"))]
    let _ = (app, slot, track);
}

#[tauri::command]
async fn save_config(cfg: AppConfig, state: State<'_, AppState>) -> Result<(), String> {
    let discord_enabled = cfg.discord_rpc.unwrap_or(true);
    let show_track = cfg.discord_show_track.unwrap_or(true);
    let show_artist = cfg.discord_show_artist.unwrap_or(true);
    let show_cover = cfg.discord_show_cover.unwrap_or(true);
    let show_status = cfg.discord_show_status.unwrap_or(true);
    let discord_client_id = cfg.discord_client_id.clone().unwrap_or_default();

    state.discord.set_options(
        discord_enabled,
        show_track,
        show_artist,
        show_cover,
        show_status,
        discord_client_id,
    );

    let sc = state.sc.clone();
    tokio::task::spawn_blocking(move || sc.save_config(&cfg))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn get_profile(state: State<'_, AppState>) -> Result<Value, String> {
    state.sc.get_profile().await
}

#[tauri::command]
async fn get_likes(limit: Option<usize>, state: State<'_, AppState>) -> Result<Vec<FormattedTrack>, String> {
    state.sc.get_liked_tracks(limit.unwrap_or(500)).await
}

#[tauri::command]
async fn sync_likes(state: State<'_, AppState>) -> Result<Vec<FormattedTrack>, String> {
    state.sc.get_liked_tracks(0).await
}

#[tauri::command]
async fn get_lyrics(title: String, artist: String, duration: Option<f64>, state: State<'_, AppState>) -> Result<Value, String> {
    state.sc.fetch_lyrics(title, artist, duration).await
}

#[tauri::command]
async fn transcribe_track(
    track_id: Value,
    stream_url: String,
    precise: Option<bool>,
    title: Option<String>,
    artist: Option<String>,
    prompt: Option<String>,
    state: State<'_, AppState>
) -> Result<Value, String> {
    let id_str = if let Some(n) = track_id.as_i64() {
        n.to_string()
    } else if let Some(s) = track_id.as_str() {
        s.to_string()
    } else {
        track_id.to_string().trim_matches(&['"', '\''][..]).to_string()
    };
    state.sc.transcribe_audio_stream(
        &id_str,
        &stream_url,
        precise.unwrap_or(false),
        title.as_deref(),
        artist.as_deref(),
        prompt.as_deref(),
    ).await
}

#[tauri::command]
fn log_debug(msg: String) {
    use std::io::Write;
    static LOG_TX: OnceLock<std::sync::mpsc::SyncSender<String>> = OnceLock::new();
    let tx = LOG_TX.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::sync_channel::<String>(512);
        std::thread::spawn(move || {
            #[cfg(target_os = "linux")]
            let log_path = resolve_config_path().with_file_name("debug_play.log");
            #[cfg(not(target_os = "linux"))]
            let log_path = std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.join("debug_play.log")))
                .unwrap_or_else(|| std::path::PathBuf::from("debug_play.log"));

            if let Ok(meta) = std::fs::metadata(&log_path) {
                if meta.len() > 1_048_576 {
                    let _ = std::fs::write(&log_path, b"");
                }
            }

            let mut file = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&log_path)
                .ok();

            for line in rx {
                if file.is_none() {
                    file = std::fs::OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(&log_path)
                        .ok();
                }
                if let Some(ref mut f) = file {
                    if writeln!(f, "{}", line).is_err() {
                        file = None;
                    }
                }
            }
        });
        tx
    });
    let _ = tx.try_send(msg);
}

#[tauri::command]
async fn get_stream_url(track_id: Value, state: State<'_, AppState>) -> Result<String, String> {
    let started = std::time::Instant::now();
    let res = tokio::time::timeout(
        std::time::Duration::from_secs(35),
        state.sc.resolve_stream_url(track_id),
    )
    .await
    .unwrap_or_else(|_| Err("Превышено время ожидания аудиопотока".to_string()));
    match &res {
        Ok(_) => log_debug(format!("[Rust] get_stream_url succeeded in {}ms", started.elapsed().as_millis())),
        Err(err) => log_debug(format!("[Rust] get_stream_url failed in {}ms: {}", started.elapsed().as_millis(), err)),
    }
    res
}

#[tauri::command]
async fn toggle_like(track: FormattedTrack, should_like: bool, state: State<'_, AppState>) -> Result<Option<String>, String> {
    state.sc.toggle_like(track, should_like).await
}

#[tauri::command]
async fn search_tracks(query: String, provider: Option<String>, offset: Option<usize>, state: State<'_, AppState>) -> Result<Vec<FormattedTrack>, String> {
    let clean = query.trim();
    if clean.is_empty() {
        return Ok(Vec::new());
    }
    let prov = provider.as_deref().unwrap_or("all");
    let tracks = MultiProviders::search_unified(state.sc.http_client(), &state.sc, clean, Some(prov), offset).await;
    Ok(tracks)
}

#[tauri::command]
async fn search_artists(query: String, limit: Option<usize>, state: State<'_, AppState>) -> Result<Vec<soundcloud::FormattedArtist>, String> {
    state.sc.search_artists(&query, limit).await
}

#[tauri::command]
async fn get_artist(query: String, state: State<'_, AppState>) -> Result<soundcloud::FormattedArtist, String> {
    state.sc.get_artist(&query).await
}

#[tauri::command]
async fn get_artist_tracks(user_id: Value, limit: Option<usize>, state: State<'_, AppState>) -> Result<Vec<FormattedTrack>, String> {
    state.sc.get_artist_tracks(user_id, limit).await
}

#[tauri::command]
async fn get_artist_albums(user_id: Value, limit: Option<usize>, state: State<'_, AppState>) -> Result<Vec<soundcloud::FormattedAlbum>, String> {
    state.sc.get_artist_albums(user_id, limit).await
}

#[tauri::command]
async fn resolve_tracks(ids: Vec<Value>, state: State<'_, AppState>) -> Result<Vec<FormattedTrack>, String> {
    state.sc.resolve_tracks(ids).await
}

#[tauri::command]
async fn get_mixed_selections(state: State<'_, AppState>) -> Result<Value, String> {
    state.sc.get_mixed_selections().await
}

#[tauri::command]
async fn get_system_playlist(urn: String, state: State<'_, AppState>) -> Result<Value, String> {
    state.sc.get_system_playlist(&urn).await
}

#[tauri::command]
async fn get_playlist_tracks(playlist_id: u64, state: State<'_, AppState>) -> Result<Vec<FormattedTrack>, String> {
    state.sc.get_playlist_tracks(playlist_id).await
}

#[tauri::command]
async fn get_user_playlists(state: State<'_, AppState>) -> Result<Vec<Value>, String> {
    state.sc.get_user_playlists().await
}

#[tauri::command]
async fn get_related_tracks(track_id: Value, state: State<'_, AppState>) -> Result<Vec<FormattedTrack>, String> {
    state.sc.get_related_tracks(track_id).await
}

#[tauri::command]
fn open_browser_login() -> Result<(), String> {
    open_url(auth_server::begin_browser_login()?)
}

#[tauri::command]
async fn set_oauth_token(token: String, state: State<'_, AppState>) -> Result<Value, String> {
    state.sc.set_oauth_token(&token).await
}

#[tauri::command]
async fn open_in_app_login(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    use tauri::Manager;
    if let Some(existing) = app.get_webview_window("soundcloud_login") {
        let _ = existing.set_focus();
        return Ok(());
    }

    // Isolated, always-fresh profile for the login webview.
    // This guarantees that no leftover SoundCloud cookies can silently re-authorize
    // a previously saved account, and forces a real sign-in every time.
    #[cfg(target_os = "windows")]
    let login_data_dir = {
        let base = std::env::var("LOCALAPPDATA")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| std::env::temp_dir());
        let dir = base.join("com.onyx.player").join("login-webview");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        dir
    };

    let login_nonce = auth_server::random_ticket()?;
    let auth_script = r#"
        (function() {
            if (window.top !== window || location.origin !== 'https://soundcloud.com') return;
            if (window.__ONYX_AUTH_INJECTED__) return;
            window.__ONYX_AUTH_INJECTED__ = true;

            var tokenFound = false;

            function sendToken(tok) {
                if (tokenFound || !tok) return;
                tok = decodeURIComponent(tok).trim();
                if (tok.length < 10) return;
                tokenFound = true;

                try {
                    var banner = document.createElement('div');
                    banner.style.cssText = 'position:fixed;top:0;left:0;right:0;z-index:9999999;background:#ff5500;color:#fff;text-align:center;padding:12px;font-family:sans-serif;font-size:13px;font-weight:bold;box-shadow:0 4px 16px rgba(0,0,0,0.5);';
                    banner.innerText = '✨ Авторизация успешна! Подключаем аккаунт к ONYX...';
                    document.body.appendChild(banner);
                } catch(e) {}

                setTimeout(function() {
                    window.location.href = 'https://soundcloud.com/?onyx_login=__ONYX_NONCE__#onyx_oauth_token=' + encodeURIComponent(tok);
                }, 300);
            }

            function check() {
                if (tokenFound) return;
                try {
                    var m = document.cookie.match(/(?:^|;\s*)oauth_token=([^;]+)/);
                    if (m && m[1]) {
                        sendToken(m[1]);
                        return;
                    }
                } catch(e) {}

                try {
                    for (var i = 0; i < localStorage.length; i++) {
                        var k = localStorage.key(i);
                        if (k === 'oauth_token' || k === 'sc_oauth_token') {
                            var v = localStorage.getItem(k);
                            if (v && v.length > 10) {
                                sendToken(v);
                                return;
                            }
                        }
                    }
                } catch(e) {}
            }

            try {
                var originalFetch = window.fetch;
                window.fetch = function(input, init) {
                    try {
                        var requestUrl = input instanceof Request ? input.url : input;
                        if (new URL(requestUrl, location.href).origin === 'https://api-v2.soundcloud.com' && init && init.headers) {
                            var auth = null;
                            if (init.headers instanceof Headers) {
                                auth = init.headers.get('Authorization') || init.headers.get('authorization');
                            } else if (typeof init.headers === 'object') {
                                auth = init.headers['Authorization'] || init.headers['authorization'];
                            }
                            if (auth && typeof auth === 'string') {
                                var mAuth = auth.match(/OAuth\s+([^\s;]+)/i) || auth.match(/Bearer\s+([^\s;]+)/i);
                                if (mAuth && mAuth[1]) {
                                    sendToken(mAuth[1]);
                                }
                            }
                        }
                    } catch(e) {}
                    return originalFetch.apply(this, arguments);
                };
            } catch(e) {}

            try {
                var xhrOrigins = new WeakMap();
                var origOpen = XMLHttpRequest.prototype.open;
                XMLHttpRequest.prototype.open = function(method, url) {
                    try { xhrOrigins.set(this, new URL(url, location.href).origin); } catch(e) { xhrOrigins.delete(this); }
                    return origOpen.apply(this, arguments);
                };
                var origSetHeader = XMLHttpRequest.prototype.setRequestHeader;
                XMLHttpRequest.prototype.setRequestHeader = function(header, value) {
                    try {
                        if (xhrOrigins.get(this) === 'https://api-v2.soundcloud.com' && header && header.toLowerCase() === 'authorization' && value) {
                            var mAuth = value.match(/OAuth\s+([^\s;]+)/i) || value.match(/Bearer\s+([^\s;]+)/i);
                            if (mAuth && mAuth[1]) {
                                sendToken(mAuth[1]);
                            }
                        }
                    } catch(e) {}
                    return origSetHeader.apply(this, arguments);
                };
            } catch(e) {}

            setInterval(check, 600);
            check();
        })();
    "#.replace("__ONYX_NONCE__", &login_nonce);

    let target_url: tauri::Url = "https://soundcloud.com/signin".parse().unwrap();
    let app_handle = app.clone();
    let sc_clone = state.sc.clone();

    let mut builder = tauri::WebviewWindowBuilder::new(
        &app,
        "soundcloud_login",
        tauri::WebviewUrl::External(target_url)
    )
    .title("Вход в SoundCloud — ONYX")
    .inner_size(540.0, 720.0)
    .center()
    .initialization_script(auth_script);

    #[cfg(target_os = "windows")]
    {
        builder = builder.data_directory(login_data_dir);
    }

    let app_nav = app_handle.clone();
    let sc_nav = sc_clone.clone();

    // IMPORTANT: this callback runs inside WebView2's COM event handler
    // (NavigationStarting) on the UI thread. A panic raised here cannot unwind and
    // aborts the whole process, which is why the app used to vanish right after the
    // token was captured. Therefore:
    //   * never call `tokio::spawn` here - this thread is outside the Tokio runtime;
    //   * never let a panic escape - catch it and keep the app alive.
    builder = builder.on_navigation(move |url| {
        let app_inner = app_nav.clone();
        let sc_inner = sc_nav.clone();

        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            handle_oauth_navigation(url, &login_nonce, &app_inner, &sc_inner)
        })) {
            Ok(allow) => allow,
            Err(payload) => {
                let msg = payload
                    .downcast_ref::<&str>()
                    .map(|s| s.to_string())
                    .or_else(|| payload.downcast_ref::<String>().cloned())
                    .unwrap_or_else(|| "unknown panic".to_string());
                use std::io::Write;
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open("panic.log") {
                    let _ = writeln!(f, "PANIC caught in sign-in navigation handler: {}", msg);
                }
                true
            }
        }
    });

    let _win = builder.build().map_err(|e| e.to_string())?;

    Ok(())
}

#[tauri::command]
fn close_login_window(app: tauri::AppHandle) -> Result<(), String> {
    use tauri::Manager;
    if let Some(win) = app.get_webview_window("soundcloud_login") {
        let _ = win.hide();
        let _ = win.close();
    }
    Ok(())
}

/// Handles a navigation performed by the sign-in webview.
///
/// When the injected script puts `onyx_oauth_token=<token>` in the URL fragment,
/// the token must be captured: the navigation itself is cancelled and the token is
/// validated/persisted asynchronously. Returns `true` when the navigation is allowed.
///
/// This function is called from WebView2's COM event handler, so it must never panic
/// and must never rely on a Tokio runtime context on the calling thread.
fn handle_oauth_navigation(
    url: &tauri::Url,
    nonce: &str,
    app: &tauri::AppHandle,
    sc: &Arc<SoundCloudClient>,
) -> bool {
    const MARKER: &str = "onyx_oauth_token=";
    let Some(encoded) = url.fragment().and_then(|fragment| fragment.strip_prefix(MARKER)) else {
        return true;
    };
    if url.origin().ascii_serialization() != "https://soundcloud.com"
        || !url.query_pairs().any(|(name, value)| name == "onyx_login" && value == nonce)
    {
        return false;
    }
    let Ok(decoded) = urlencoding::decode(encoded) else { return false; };
    let trimmed = decoded.trim().trim_matches(&['"', '\''][..]).trim().to_string();
    if trimmed.is_empty() {
        return false;
    }

    let app_inner = app.clone();
    let sc_inner = sc.clone();

    // Background work must be dispatched through Tauri's global runtime: the caller
    // thread (UI thread inside WebView2) has no Tokio reactor of its own.
    tauri::async_runtime::spawn(async move {
        use tauri::{Emitter, Manager};

        if let Some(win) = app_inner.get_webview_window("soundcloud_login") {
            let _ = win.hide();
        }

        // Validate the token with SoundCloud BEFORE persisting anything.
        // An expired token must surface an error instead of silently
        // restoring the previously cached account.
        match sc_inner.set_oauth_token(&trimmed).await {
            Ok(mut res_data) => {
                if res_data.get("likes").and_then(Value::as_array).is_none() {
                    let fresh_likes = sc_inner.get_liked_tracks(500).await.unwrap_or_else(|_| sc_inner.load_local_likes());
                    if let Some(obj) = res_data.as_object_mut() {
                        if let Ok(val) = serde_json::to_value(&fresh_likes) {
                            obj.insert("likes".to_string(), val);
                        }
                    }
                }
                let _ = app_inner.emit("sc_auth_success", &res_data);
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                if let Some(win) = app_inner.get_webview_window("soundcloud_login") {
                    let _ = win.close();
                }
            }
            Err(e) => {
                let _ = app_inner.emit("sc_auth_error", e);
                // Keep the sign-in window visible so the user can retry.
                if let Some(win) = app_inner.get_webview_window("soundcloud_login") {
                    let _ = win.show();
                    let _ = win.set_focus();
                }
            }
        }
    });

    false
}

#[tauri::command]
fn open_url(url: String) -> Result<(), String> {
    let url = tauri::Url::parse(url.trim()).map_err(|_| "Некорректная ссылка".to_string())?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none()
        || !url.username().is_empty() || url.password().is_some()
    {
        return Err("Разрешены только ссылки HTTP и HTTPS без учётных данных".to_string());
    }
    #[cfg(windows)]
    {
        use std::ptr::null;
        use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
        let target: Vec<u16> = url.as_str().encode_utf16().chain([0]).collect();
        // Pass the parsed URL to the registered browser without a command interpreter.
        let result = unsafe { ShellExecuteW(std::ptr::null_mut(), null(), target.as_ptr(), null(), null(), SW_SHOWNORMAL) };
        if result as isize <= 32 {
            return Err("Не удалось открыть ссылку в браузере".to_string());
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
        std::process::Command::new(opener).arg(url.as_str()).spawn()
            .map(|_| ()).map_err(|error| error.to_string())
    }
}

#[tauri::command]
fn update_discord_activity(
    playback: DiscordPlayback,
    state: State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    if let Some(mpris) = app.try_state::<mpris::MprisManager>() {
        mpris.update(
            playback.title.clone(),
            playback.artist.clone(),
            playback.cover.clone(),
            playback.is_playing,
            playback.duration,
        );
    }
    #[cfg(not(target_os = "linux"))]
    let _ = app;
    state.discord.set_activity(playback);
    Ok(())
}

#[tauri::command]
fn clear_discord_activity(state: State<'_, AppState>, app: tauri::AppHandle) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    if let Some(mpris) = app.try_state::<mpris::MprisManager>() {
        mpris.clear();
    }
    #[cfg(not(target_os = "linux"))]
    let _ = app;
    state.discord.clear_activity();
    Ok(())
}

#[tauri::command]
fn win_start_drag(window: tauri::Window) -> Result<(), String> {
    window.start_dragging().map_err(|e| e.to_string())
}

#[tauri::command]
fn win_minimize(window: tauri::Window) -> Result<(), String> {
    window.minimize().map_err(|e| e.to_string())
}

#[tauri::command]
fn win_toggle_maximize(window: tauri::Window) -> Result<(), String> {
    if window.is_maximized().map_err(|e| e.to_string())? {
        window.unmaximize().map_err(|e| e.to_string())
    } else {
        window.maximize().map_err(|e| e.to_string())
    }
}

#[cfg(target_os = "linux")]
unsafe extern "C" {
    fn mallopt(param: std::os::raw::c_int, value: std::os::raw::c_int) -> std::os::raw::c_int;
    fn malloc_trim(pad: usize) -> std::os::raw::c_int;
}

#[cfg(target_os = "linux")]
fn configure_webkit_low_memory() {}

#[cfg(not(target_os = "linux"))]
fn configure_webkit_low_memory() {}

#[cfg(target_os = "linux")]
fn trim_rust_heap() {
    unsafe {
        malloc_trim(0);
    }
}

#[cfg(not(target_os = "linux"))]
fn trim_rust_heap() {}

#[cfg(target_os = "linux")]
fn trim_process_memory() {
    unsafe {
        malloc_trim(0);
    }
}

#[cfg(not(target_os = "linux"))]
fn trim_process_memory() {}

#[derive(Clone, Default, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BgPlaybackSnapshot {
    pub queue: Vec<Value>,
    pub current_index: usize,
    pub active_slot: usize,
    pub is_playing: bool,
    pub is_repeat: bool,
    pub is_shuffle: bool,
}

#[derive(Default)]
pub struct BgPlaybackState {
    pub queue: Vec<Value>,
    pub current_index: usize,
    pub active_slot: usize,
    pub is_playing: bool,
    pub is_repeat: bool,
    pub is_shuffle: bool,
    pub has_active_audio: bool,
}

#[derive(Default)]
pub struct BgPlaybackController {
    pub inner: tokio::sync::Mutex<BgPlaybackState>,
    pub headless_active: AtomicBool,
}

#[cfg(target_os = "linux")]
fn save_position_on_exit(app: &tauri::AppHandle) {
    let bg = app.state::<Arc<BgPlaybackController>>();
    let Ok(state) = bg.inner.try_lock() else { return };
    let Some(id) = state.queue.get(state.current_index).and_then(|track| track.get("id")) else {
        return;
    };
    let Ok(audio) = linux_audio::linux_audio_get_state(state.active_slot) else { return };
    // An idle slot has no position. Keep the saved seek target during startup.
    if audio.error.is_none() && !audio.ended && (audio.position > 0.0 || audio.duration > 0.0) {
        if let Err(error) = app.state::<AppState>().sc.save_playback_position(id, audio.position) {
            log_debug(format!("Failed to save playback position: {error}"));
        }
    }
}

#[tauri::command]
async fn sync_bg_playback(
    snapshot: BgPlaybackSnapshot,
    bg: State<'_, Arc<BgPlaybackController>>,
) -> Result<(), String> {
    let mut guard = bg.inner.lock().await;
    guard.queue = snapshot.queue;
    guard.current_index = snapshot.current_index;
    guard.active_slot = snapshot.active_slot.min(1);
    guard.is_playing = snapshot.is_playing;
    guard.is_repeat = snapshot.is_repeat;
    guard.is_shuffle = snapshot.is_shuffle;
    guard.has_active_audio = !guard.queue.is_empty();
    Ok(())
}

#[tauri::command]
async fn get_bg_playback_state(
    bg: State<'_, Arc<BgPlaybackController>>,
) -> Result<Value, String> {
    let guard = bg.inner.lock().await;
    let st = linux_audio::linux_audio_get_state(guard.active_slot).unwrap_or(linux_audio::LinuxAudioState {
        position: 0.0,
        duration: 0.0,
        paused: true,
        ended: false,
        error: None,
        spectrum: Vec::new(),
    });
    let track = guard.queue.get(guard.current_index).cloned();
    let has_active = guard.has_active_audio && track.is_some() && (!st.paused || st.position > 0.0 || st.duration > 0.0);
    Ok(serde_json::json!({
        "hasActiveAudio": has_active,
        "activeSlot": guard.active_slot,
        "currentIndex": guard.current_index,
        "track": track,
        "queue": if has_active { guard.queue.clone() } else { Vec::new() },
        "isPlaying": !st.paused && !st.ended,
        "isRepeat": guard.is_repeat,
        "isShuffle": guard.is_shuffle,
        "position": st.position,
        "duration": st.duration,
        "paused": st.paused,
        "ended": st.ended,
    }))
}

#[cfg(target_os = "linux")]
fn extract_stream_url_str(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with('{') {
        if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
            return v.get("url").and_then(|u| u.as_str()).map(|s| s.to_string());
        }
    }
    Some(trimmed.to_string())
}

#[cfg(target_os = "linux")]
async fn bg_advance_track(app: &tauri::AppHandle, delta: isize) {
    use tauri::Manager;
    let bg = app.state::<Arc<BgPlaybackController>>();
    let app_state = app.state::<AppState>();

    let (next_idx, track, slot) = {
        let mut guard = bg.inner.lock().await;
        if guard.queue.is_empty() {
            return;
        }
        let len = guard.queue.len();
        let next_idx = if delta == 0 {
            guard.current_index.min(len - 1)
        } else if guard.is_shuffle && delta > 0 && len > 1 {
            let seed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.subsec_nanos() as usize)
                .unwrap_or(1);
            (guard.current_index + 1 + (seed % (len - 1))) % len
        } else if delta > 0 {
            (guard.current_index + 1) % len
        } else {
            (guard.current_index + len - 1) % len
        };
        guard.current_index = next_idx;
        let track = guard.queue[next_idx].clone();
        (next_idx, track, guard.active_slot)
    };

    if let Ok(raw) = app_state.sc.resolve_stream_url(track.clone()).await {
        if let Some(url) = extract_stream_url_str(&raw) {
            if linux_audio::linux_audio_set_src(slot, url).is_ok() {
                let _ = linux_audio::linux_audio_play(slot);
                {
                    let mut guard = bg.inner.lock().await;
                    guard.is_playing = true;
                    guard.has_active_audio = true;
                }
                let title = track.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let artist = track.get("artist").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let cover = track.get("cover").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let dur_ms = track.get("duration_ms").and_then(|v| v.as_u64()).unwrap_or(0);
                let track_id = track.get("id").map(|v| v.to_string()).unwrap_or_default();

                let dur_secs = (dur_ms as f64) / 1000.0;
                if let Some(mpris) = app.try_state::<mpris::MprisManager>() {
                    mpris.update(title.clone(), artist.clone(), cover.clone(), true, dur_secs);
                }
                app_state.discord.set_activity(discord::DiscordPlayback {
                    title,
                    artist,
                    cover,
                    permalink_url: track.get("permalink_url").and_then(|v| v.as_str()).map(|s| s.to_string()),
                    is_playing: true,
                    is_buffering: false,
                    position: 0.0,
                    duration: dur_secs,
                    rate: 1.0,
                });

                // Persist updated track to config.json session without blocking Tokio worker
                let sc_clone = app_state.sc.clone();
                let track_clone = track.clone();
                let _ = tokio::task::spawn_blocking(move || {
                    let mut cfg = sc_clone.load_config();
                    if let Some(sess) = cfg.session.as_mut().and_then(|v| v.as_object_mut()) {
                        sess.insert("trackIndex".to_string(), Value::from(next_idx));
                        if !track_id.is_empty() {
                            sess.insert("trackId".to_string(), Value::String(track_id.trim_matches('"').to_string()));
                        }
                        sess.insert("track".to_string(), track_clone);
                        sess.insert("currentTime".to_string(), Value::from(0.0));
                        let now_ms = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_millis() as u64)
                            .unwrap_or(0);
                        sess.insert("savedAt".to_string(), Value::from(now_ms));
                        let _ = sc_clone.save_config(&cfg);
                    }
                }).await;
            }
        }
    }
}

#[cfg(target_os = "linux")]
pub(crate) fn handle_headless_mpris(app: &tauri::AppHandle, cmd: &str) {
    use tauri::Manager;
    let app = app.clone();
    let cmd = cmd.to_string();
    tauri::async_runtime::spawn(async move {
        let bg = app.state::<Arc<BgPlaybackController>>();
        let (slot, track) = {
            let guard = bg.inner.lock().await;
            (guard.active_slot, guard.queue.get(guard.current_index).cloned())
        };
        match cmd.as_str() {
            "next" => bg_advance_track(&app, 1).await,
            "prev" => bg_advance_track(&app, -1).await,
            "play" => {
                let _ = linux_audio::linux_audio_play(slot);
                let mut guard = bg.inner.lock().await;
                guard.is_playing = true;
                if let Some(t) = track {
                    let title = t.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let artist = t.get("artist").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let cover = t.get("cover").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let dur_ms = t.get("duration_ms").and_then(|v| v.as_u64()).unwrap_or(0);
                    if let Some(mpris) = app.try_state::<mpris::MprisManager>() {
                        mpris.update(title, artist, cover, true, (dur_ms as f64) / 1000.0);
                    }
                }
            }
            "pause" => {
                let _ = linux_audio::linux_audio_pause(slot);
                let mut guard = bg.inner.lock().await;
                guard.is_playing = false;
                if let Some(t) = track {
                    let title = t.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let artist = t.get("artist").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let cover = t.get("cover").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let dur_ms = t.get("duration_ms").and_then(|v| v.as_u64()).unwrap_or(0);
                    if let Some(mpris) = app.try_state::<mpris::MprisManager>() {
                        mpris.update(title, artist, cover, false, (dur_ms as f64) / 1000.0);
                    }
                }
            }
            "play_pause" => {
                let st = linux_audio::linux_audio_get_state(slot).ok();
                let currently_paused = st.as_ref().map(|s| s.paused).unwrap_or(true);
                if currently_paused {
                    let _ = linux_audio::linux_audio_play(slot);
                } else {
                    let _ = linux_audio::linux_audio_pause(slot);
                }
                let now_playing = currently_paused;
                let mut guard = bg.inner.lock().await;
                guard.is_playing = now_playing;
                if let Some(t) = track {
                    let title = t.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let artist = t.get("artist").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let cover = t.get("cover").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let dur_ms = t.get("duration_ms").and_then(|v| v.as_u64()).unwrap_or(0);
                    if let Some(mpris) = app.try_state::<mpris::MprisManager>() {
                        mpris.update(title, artist, cover, now_playing, (dur_ms as f64) / 1000.0);
                    }
                }
            }
            _ => {}
        }
    });
}

#[cfg(target_os = "linux")]
fn start_headless_watcher(app: tauri::AppHandle) {
    use tauri::Manager;
    let bg = app.state::<Arc<BgPlaybackController>>();
    if bg.headless_active.swap(true, Ordering::AcqRel) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let mut ticks = 0u32;
        loop {
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            let bg = app.state::<Arc<BgPlaybackController>>();
            if !bg.headless_active.load(Ordering::Acquire) || app.get_webview_window("main").is_some() {
                bg.headless_active.store(false, Ordering::Release);
                break;
            }
            let (slot, has_audio, is_repeat, track_id) = {
                let guard = bg.inner.lock().await;
                let id = guard.queue.get(guard.current_index).and_then(|track| track.get("id")).cloned();
                (guard.active_slot, guard.has_active_audio, guard.is_repeat, id)
            };
            if !has_audio {
                continue;
            }
            if let Ok(st) = linux_audio::linux_audio_get_state(slot) {
                if st.ended {
                    if is_repeat {
                        let _ = linux_audio::linux_audio_seek(slot, 0.0);
                        let _ = linux_audio::linux_audio_play(slot);
                    } else {
                        bg_advance_track(&app, 1).await;
                    }
                    ticks = 0;
                    continue;
                }
                ticks += 1;
                if !st.paused && st.error.is_none() && ticks >= 10 {
                    ticks = 0;
                    let Some(id) = track_id else { continue };
                    let sc_clone = app.state::<AppState>().sc.clone();
                    let pos = st.position;
                    let _ = tokio::task::spawn_blocking(move || {
                        let _ = sc_clone.save_playback_position(&id, pos);
                    }).await;
                }
            }
        }
    });
}

pub(crate) fn recreate_or_show_main_window(app: &tauri::AppHandle) {
    use tauri::Manager;
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_skip_taskbar(false);
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        emit_main_visibility(&w, true);
        return;
    }
    let app_handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(w) = app_handle.get_webview_window("main") {
            let _ = w.set_skip_taskbar(false);
            let _ = w.show();
            let _ = w.unminimize();
            let _ = w.set_focus();
            emit_main_visibility(&w, true);
            return;
        }
        let bg = app_handle.state::<Arc<BgPlaybackController>>();
        bg.headless_active.store(false, Ordering::Release);
        let startup_shown = app_handle.state::<Arc<AtomicBool>>();
        startup_shown.store(false, Ordering::Release);
        if let Some(win_cfg) = app_handle.config().app.windows.first().cloned() {
            if let Ok(w) = tauri::WebviewWindowBuilder::from_config(&app_handle, &win_cfg).and_then(|b| b.build()) {
                let app_state = app_handle.state::<AppState>();
                let cfg = app_state.sc.load_config();
                let bg_color = theme_bg_color(cfg.theme.as_deref());
                let _ = w.set_background_color(Some(bg_color));
                if let Some(icon) = app_handle.default_window_icon() {
                    let _ = w.set_icon(icon.clone());
                }
                let _ = w.set_skip_taskbar(false);
                // Window stays hidden until frontend calls win_show after restoring session & active track
                let app_for_fallback = app_handle.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(10));
                    let shown = app_for_fallback.state::<Arc<AtomicBool>>();
                    if !shown.swap(true, Ordering::AcqRel) {
                        if let Some(win) = app_for_fallback.get_webview_window("main") {
                            let _ = win.show();
                        }
                    }
                });
            }
        }
    });
}

#[tauri::command]
fn win_close(window: tauri::Window) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        use tauri::Manager;
        let app = window.app_handle().clone();
        start_headless_watcher(app);
        window.destroy().map_err(|e| e.to_string())?;
        trim_process_memory();
        Ok(())
    }
    #[cfg(not(target_os = "linux"))]
    {
        // Background mode: hide window to tray / background so music continues playing
        let _ = window.set_skip_taskbar(true);
        window.hide().map_err(|e| e.to_string())?;
        emit_main_visibility(&window, false);
        trim_process_memory();
        Ok(())
    }
}

#[tauri::command]
fn win_exit(app_handle: tauri::AppHandle) {
    app_handle.exit(0);
}

#[tauri::command]
fn win_show(window: tauri::Window, startup_shown: State<'_, Arc<AtomicBool>>) -> Result<(), String> {
    if startup_shown.swap(true, Ordering::AcqRel) {
        return Ok(());
    }
    let _ = window.set_skip_taskbar(false);
    let _ = window.show();
    let _ = window.unminimize();
    let res = window.set_focus().map_err(|e| e.to_string());
    emit_main_visibility(&window, true);
    res
}

fn wallpaper_path() -> PathBuf {
    resolve_config_path().with_file_name("custom_wallpaper.dat")
}

#[tauri::command]
async fn save_custom_wallpaper(data: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        use std::io::Write;
        let path = wallpaper_path();
        let directory = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(std::path::Path::new("."));
        let mut staged = tempfile::Builder::new()
            .prefix(".onyx-wallpaper-")
            .tempfile_in(directory)
            .map_err(|e| e.to_string())?;
        staged.write_all(data.as_bytes()).map_err(|e| e.to_string())?;
        staged.flush().map_err(|e| e.to_string())?;
        staged.persist(path).map_err(|e| e.error.to_string())?;
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn load_custom_wallpaper() -> Result<String, String> {
    tokio::task::spawn_blocking(|| match std::fs::read_to_string(wallpaper_path()) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        result => result.map_err(|e| e.to_string()),
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn clear_custom_wallpaper() -> Result<(), String> {
    tokio::task::spawn_blocking(|| match std::fs::remove_file(wallpaper_path()) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        result => result.map_err(|e| e.to_string()),
    })
    .await
    .map_err(|e| e.to_string())?
}

fn resolve_config_path() -> PathBuf {
    if let Ok(exe_dir) = std::env::current_exe() {
        if let Some(parent) = exe_dir.parent() {
            let candidate = parent.join("config.json");
            if candidate.exists() {
                if let Ok(f) = std::fs::OpenOptions::new().write(true).open(&candidate) {
                    drop(f);
                    return candidate;
                }
            } else if tempfile::NamedTempFile::new_in(parent).is_ok() {
                return candidate;
            }
        }
    }
    let config_dir = std::env::var("APPDATA")
        .or_else(|_| std::env::var("LOCALAPPDATA"))
        .or_else(|_| std::env::var("XDG_CONFIG_HOME"))
        .or_else(|_| std::env::var("HOME").map(|h| format!("{}/.config", h)))
        .unwrap_or_else(|_| ".".to_string());
    let onyx_dir = PathBuf::from(&config_dir).join("com.onyx.player");
    let legacy_dir = PathBuf::from(&config_dir).join("com.soundcloud.desktop");
    if !onyx_dir.exists() && legacy_dir.exists() {
        let _ = std::fs::create_dir_all(&onyx_dir);
        let _ = std::fs::copy(legacy_dir.join("config.json"), onyx_dir.join("config.json"));
        let _ = std::fs::copy(legacy_dir.join("likes.json"), onyx_dir.join("likes.json"));
    }
    let _ = std::fs::create_dir_all(&onyx_dir);
    onyx_dir.join("config.json")
}

fn theme_bg_color(theme: Option<&str>) -> tauri::utils::config::Color {
    match theme.unwrap_or("wine") {
        "light" => tauri::utils::config::Color(248, 250, 252, 255), // #f8fafc Clean Light
        "oled" => tauri::utils::config::Color(0, 0, 0, 255),       // #000000 OLED
        "cyan" => tauri::utils::config::Color(3, 4, 9, 255),       // #030409 Cyber Neon
        "emerald" => tauri::utils::config::Color(6, 9, 8, 255),    // #060908 Emerald
        "amethyst" => tauri::utils::config::Color(8, 6, 15, 255),  // #08060f Amethyst
        "sunset" => tauri::utils::config::Color(10, 7, 10, 255),   // #0a070a Sunset
        "midnight" => tauri::utils::config::Color(5, 7, 17, 255),  // #050711 Midnight
        "flame" => tauri::utils::config::Color(9, 8, 12, 255),     // #09080c Flame
        _ => tauri::utils::config::Color(8, 7, 13, 255),          // #08070d Wine
    }
}

#[tauri::command]
fn set_player_background(window: tauri::WebviewWindow, rgb: [u8; 3]) -> Result<(), String> {
    let [red, green, blue] = rgb;
    window
        .set_background_color(Some(tauri::utils::config::Color(red, green, blue, 255)))
        .map_err(|error| error.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("MALLOC_ARENA_MAX").is_none() {
            std::env::set_var("MALLOC_ARENA_MAX", "2");
        }
        // Keep the legacy X11/AppImage workaround. Native Wayland needs DMA-BUF for proper rendering.
        if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none()
            && (std::env::var_os("WAYLAND_DISPLAY").is_none()
                || std::env::var_os("APPIMAGE").is_some()
                || std::env::var("GDK_BACKEND").as_deref() == Ok("x11"))
        {
            std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
        }
        if std::env::var_os("JSC_useFTLJIT").is_none() {
            std::env::set_var("JSC_useFTLJIT", "false");
        }
        unsafe {
            // M_ARENA_MAX (-8): keep glibc arenas minimal across tokio/GStreamer/WebKit child processes.
            mallopt(-8, 2);
        }
    }
    #[cfg(target_os = "windows")]
    {
        let existing = std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGS").unwrap_or_default();
        if !existing.contains("--disable-background-timer-throttling") {
            let bg_flags = "--disable-background-timer-throttling --disable-renderer-backgrounding --disable-backgrounding-occluded-windows --autoplay-policy=no-user-gesture-required --js-flags=--optimize-for-size";
            let new_args = if existing.is_empty() {
                bg_flags.to_string()
            } else {
                format!("{} {}", existing, bg_flags)
            };
            std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGS", new_args);
        }
    }
    let config_path = resolve_config_path();

    let sc = Arc::new(SoundCloudClient::new(config_path));
    let discord = DiscordManager::new();

    let cfg = sc.load_config();
    let bg_color = theme_bg_color(cfg.theme.as_deref());

    let state = AppState { sc, discord };
    let startup_shown = Arc::new(AtomicBool::new(false));

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            recreate_or_show_main_window(app);
        }))
        .manage(MainVisibilityState::default())
        .manage(startup_shown.clone())
        .manage(Arc::new(BgPlaybackController::default()))
        .manage(state)
        .manage(offline::Downloads::default())
        .setup(move |app| {
            #[cfg(all(windows, target_arch = "x86_64"))]
            updater::start(app.handle())?;

            use tauri::Manager;
            #[cfg(target_os = "linux")]
            app.manage(mpris::MprisManager::start(app.handle().clone()));
            auth_server::start_auth_server(app.state::<AppState>().sc.clone(), app.handle().clone());
            configure_webkit_low_memory();
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_background_color(Some(bg_color));
                if let Some(icon) = app.default_window_icon() {
                    let _ = window.set_icon(icon.clone());
                }
                let win_clone = window.clone();
                std::thread::spawn(move || {
                    // Keep the window accessible if the frontend fails during startup.
                    std::thread::sleep(std::time::Duration::from_secs(10));
                    if !startup_shown.swap(true, Ordering::AcqRel) {
                        let _ = win_clone.show();
                    }
                });
            }

            // System Tray setup for background running & tray restore
            use tauri::tray::{TrayIconBuilder, MouseButton, MouseButtonState, TrayIconEvent};
            use tauri::menu::{Menu, MenuItem};

            let quit_i = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;
            let show_i = MenuItem::with_id(app, "show", "Открыть ONYX", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_i, &quit_i])?;

            if let Some(icon) = app.default_window_icon() {
                let _ = TrayIconBuilder::new()
                    .icon(icon.clone())
                    .tooltip("ONYX")
                    .menu(&menu)
                    .show_menu_on_left_click(false)
                    .on_menu_event(|app, event| {
                        match event.id.as_ref() {
                            "quit" => {
                                app.exit(0);
                            }
                            "show" => {
                                recreate_or_show_main_window(app);
                            }
                            _ => {}
                        }
                    })
                    .on_tray_icon_event(|tray, event| {
                        #[cfg(windows)]
                        let TrayIconEvent::Click {
                            button: MouseButton::Left, button_state: MouseButtonState::Up,
                            position, rect, ..
                        } = event else { return };
                        #[cfg(not(windows))]
                        let TrayIconEvent::Click {
                            button: MouseButton::Left, button_state: MouseButtonState::Up,
                            ..
                        } = event else { return };
                        let app = tray.app_handle().clone();
                        // WebView2 creation needs the UI thread free to pump messages.
                        std::thread::spawn(move || {
                            #[cfg(windows)]
                            if mini_player::show_at_tray(&app, position, rect) {
                                return;
                            }
                            if let Some(w) = app.get_webview_window("main") {
                                if let Ok(is_visible) = w.is_visible() {
                                    if is_visible {
                                        #[cfg(target_os = "linux")]
                                        {
                                            start_headless_watcher(app.clone());
                                            let _ = w.destroy();
                                        }
                                        #[cfg(not(target_os = "linux"))]
                                        {
                                            let _ = w.set_skip_taskbar(true);
                                            let _ = w.hide();
                                            emit_main_visibility(&w, false);
                                        }
                                    } else {
                                        recreate_or_show_main_window(&app);
                                    }
                                } else {
                                    recreate_or_show_main_window(&app);
                                }
                            } else {
                                recreate_or_show_main_window(&app);
                            }
                        });
                    })
                    .build(app);
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            login_account,
            logout,
            init_app,
            get_local_likes,
            get_config,
            save_config,
            set_player_background,
            get_profile,
            get_likes,
            sync_likes,
            get_stream_url,
            cache_active_audio,
            offline::list_offline_tracks,
            offline::download_offline_track,
            toggle_like,
            search_tracks,
            search_artists,
            get_artist,
            get_artist_tracks,
            get_artist_albums,
            resolve_tracks,
            get_mixed_selections,
            get_system_playlist,
            get_user_playlists,
            get_playlist_tracks,
            get_related_tracks,
            open_browser_login,
            open_in_app_login,
            set_oauth_token,
            close_login_window,
            open_url,
            linux_audio::linux_audio_init,
            linux_audio::linux_audio_set_src,
            linux_audio::linux_audio_play,
            linux_audio::linux_audio_pause,
            linux_audio::linux_audio_stop,
            linux_audio::linux_audio_seek,
            linux_audio::linux_audio_set_volume,
            linux_audio::linux_audio_set_eq,
            linux_audio::linux_audio_set_norm,
            linux_audio::linux_audio_get_state,
            update_discord_activity,
            clear_discord_activity,
            win_start_drag,
            win_minimize,
            win_toggle_maximize,
            win_close,
            win_exit,
            win_show,
            sync_bg_playback,
            get_bg_playback_state,
            log_debug,
            get_lyrics,
            transcribe_track,
            save_custom_wallpaper,
            load_custom_wallpaper,
            clear_custom_wallpaper
        ])
        .on_window_event(|window, event| {
            if window.label() == "main" && matches!(event,
                tauri::WindowEvent::Focused(_) | tauri::WindowEvent::Resized(_)
            ) {
                let visible = window.is_visible().unwrap_or(true) && !window.is_minimized().unwrap_or(false);
                emit_main_visibility(window, visible);
            }
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                // Only the main player window minimizes to tray; auxiliary windows
                // (e.g. the SoundCloud sign-in window) must be able to close normally.
                if window.label() == "main" {
                    #[cfg(target_os = "linux")]
                    {
                        let _ = api;
                        start_headless_watcher(window.app_handle().clone());
                        trim_process_memory();
                    }
                    #[cfg(not(target_os = "linux"))]
                    {
                        api.prevent_close();
                        let _ = window.set_skip_taskbar(true);
                        let _ = window.hide();
                        emit_main_visibility(window, false);
                        trim_process_memory();
                    }
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|_app_handle, event| {
            if let tauri::RunEvent::ExitRequested { api, code, .. } = event {
                // Prevent launcher from quitting when windows (like login modal or main hide) are closed
                if code.is_none() {
                    api.prevent_exit();
                } else {
                    #[cfg(target_os = "linux")]
                    save_position_on_exit(_app_handle);
                }
            }
        });
}

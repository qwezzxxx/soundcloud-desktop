mod auth_server;
mod linux_audio;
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
            if let Ok(fetched) = sc_clone.get_liked_tracks(300).await {
                use tauri::Emitter;
                let _ = app_handle.emit("likes_updated", &fetched);
            }
            let _ = sc_clone.get_mixed_selections().await;
        });
    }

    Ok(serde_json::json!({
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
    let mut cfg = state.sc.load_config();
    cfg.oauth_token = Some("".to_string());
    cfg.user_id = None;
    cfg.user_profile = None;
    cfg.cached_likes = Some(Vec::new());
    cfg.cached_mixed = None;
    cfg.session = None;
    cfg.last_tab = Some("tab-home".to_string());
    state.sc.save_raw_config(&cfg)?;
    state.discord.clear_activity();
    Ok(())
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
    state.sc.get_liked_tracks(500).await
}

#[tauri::command]
async fn push_local_likes(state: State<'_, AppState>) -> Result<usize, String> {
    state.sc.push_local_likes_to_soundcloud().await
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
    let res = state.sc.resolve_stream_url(track_id).await;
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
                    let fresh_likes = sc_inner.get_liked_tracks(500).await.unwrap_or_default();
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

#[tauri::command]
fn win_close(window: tauri::Window) -> Result<(), String> {
    // Background mode: hide window to tray / background so music continues playing
    let _ = window.set_skip_taskbar(true);
    window.hide().map_err(|e| e.to_string())?;
    emit_main_visibility(&window, false);
    Ok(())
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(target_os = "linux")]
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
    #[cfg(target_os = "windows")]
    {
        let existing = std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGS").unwrap_or_default();
        if !existing.contains("--disable-background-timer-throttling") {
            let bg_flags = "--disable-background-timer-throttling --disable-renderer-backgrounding --disable-backgrounding-occluded-windows --autoplay-policy=no-user-gesture-required";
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
    let theme_name = cfg.theme.as_deref().unwrap_or("wine");
    let bg_color = match theme_name {
        "light" => tauri::utils::config::Color(248, 250, 252, 255), // #f8fafc Clean Light
        "oled" => tauri::utils::config::Color(0, 0, 0, 255),       // #000000 OLED
        "cyan" => tauri::utils::config::Color(3, 4, 9, 255),       // #030409 Cyber Neon
        "emerald" => tauri::utils::config::Color(6, 9, 8, 255),    // #060908 Emerald
        "amethyst" => tauri::utils::config::Color(8, 6, 15, 255),  // #08060f Amethyst
        "sunset" => tauri::utils::config::Color(10, 7, 10, 255),   // #0a070a Sunset
        "midnight" => tauri::utils::config::Color(5, 7, 17, 255),  // #050711 Midnight
        "flame" => tauri::utils::config::Color(9, 8, 12, 255),     // #09080c Flame
        _ => tauri::utils::config::Color(8, 7, 13, 255),          // #08070d Wine
    };

    let state = AppState { sc, discord };
    let startup_shown = Arc::new(AtomicBool::new(false));

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            use tauri::Manager;
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_skip_taskbar(false);
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
                emit_main_visibility(&window, true);
            }
        }))
        .manage(MainVisibilityState::default())
        .manage(startup_shown.clone())
        .manage(state)
        .manage(offline::Downloads::default())
        .setup(move |app| {
            #[cfg(all(windows, target_arch = "x86_64"))]
            updater::start(app.handle())?;

            use tauri::Manager;
            #[cfg(target_os = "linux")]
            app.manage(mpris::MprisManager::start(app.handle().clone()));
            auth_server::start_auth_server(app.state::<AppState>().sc.clone(), app.handle().clone());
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
                                if let Some(w) = app.get_webview_window("main") {
                                    let _ = w.set_skip_taskbar(false);
                                    let _ = w.show();
                                    let _ = w.unminimize();
                                    let _ = w.set_focus();
                                    emit_main_visibility(&w, true);
                                }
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
                                        let _ = w.set_skip_taskbar(true);
                                        let _ = w.hide();
                                        emit_main_visibility(&w, false);
                                    } else {
                                        let _ = w.set_skip_taskbar(false);
                                        let _ = w.show();
                                        let _ = w.unminimize();
                                        let _ = w.set_focus();
                                        emit_main_visibility(&w, true);
                                    }
                                } else {
                                    let _ = w.set_skip_taskbar(false);
                                    let _ = w.show();
                                    let _ = w.unminimize();
                                    let _ = w.set_focus();
                                    emit_main_visibility(&w, true);
                                }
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
            get_profile,
            get_likes,
            sync_likes,
            push_local_likes,
            get_stream_url,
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
                    api.prevent_close();
                    let _ = window.set_skip_taskbar(true);
                    let _ = window.hide();
                    emit_main_visibility(window, false);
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
                }
            }
        });
}

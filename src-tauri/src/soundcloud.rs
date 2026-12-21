use serde::{Deserialize, Serialize};



use serde_json::Value;
use std::collections::{HashMap, HashSet};



use std::fs;



use std::path::{Path, PathBuf};
use tokio::io::AsyncWriteExt;







const DEFAULT_CLIENT_ID: &str = "QhVEWrrJKvW4uSU5u5EoI0FTXYUGzy5k";
const FAST_WHISPER_MODEL: &str = "base-q5_1";
const FAST_WHISPER_MODEL_SIZE: u64 = 59_707_625;
const SILERO_VAD_MODEL_FILE: &str = "ggml-silero-v5.1.2.bin";
const SILERO_VAD_MODEL_SIZE: u64 = 885_098;
const PRECISE_WHISPER_MODEL: &str = "large-v3-turbo-q5_0";
const PRECISE_WHISPER_MODEL_SIZE: u64 = 574_041_195;



const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36";







#[derive(Debug, Serialize, Deserialize, Clone)]



pub struct AppConfig {



    pub oauth_token: Option<String>,



    pub client_id: Option<String>,



    pub theme: Option<String>,



    pub volume: Option<u32>,



    pub user_id: Option<Value>,



    pub user_profile: Option<Value>,



    pub discord_rpc: Option<bool>,



    pub discord_client_id: Option<String>,



    pub discord_show_track: Option<bool>,



    pub discord_show_artist: Option<bool>,



    pub discord_show_cover: Option<bool>,



    pub discord_show_status: Option<bool>,



    #[serde(default)]



    pub cached_likes: Option<Vec<FormattedTrack>>,



    #[serde(default)]



    pub cached_mixed: Option<Value>,



    #[serde(default)]



    pub cached_trending: Option<Value>,



    #[serde(default)]



    pub accent_color: Option<String>,



    #[serde(default)]



    pub ui_radius: Option<String>,



    #[serde(default)]



    pub glow_intensity: Option<u32>,



    #[serde(default)]
    pub blur_enabled: Option<bool>,
    #[serde(default)]
    pub glass_blur: Option<u32>,
    #[serde(default)]
    pub progress_style: Option<String>,
    #[serde(default)]
    pub users: Option<Value>,



    #[serde(default)]



    pub custom_bg: Option<String>,



    #[serde(default)]



    pub custom_bg_dim: Option<u32>,



    #[serde(default)]



    pub ui_opacity: Option<f64>,



    #[serde(default)]



    pub mixed_updated_at: Option<u64>,



    #[serde(default)]



    pub session: Option<Value>,



    #[serde(default)]



    pub last_tab: Option<String>,
    #[serde(default)]
    pub whisper_auto_transcribe: Option<bool>,
    #[serde(default = "default_whisper_precise")]
    pub whisper_precise: bool,



}







impl Default for AppConfig {



    fn default() -> Self {



        Self {



            oauth_token: Some("".to_string()),



            client_id: Some(DEFAULT_CLIENT_ID.to_string()),



            theme: Some("oled".to_string()),



            volume: Some(80),



            user_id: None,



            user_profile: None,



            discord_rpc: Some(true),



            discord_client_id: Some("802958833214423081".to_string()),



            discord_show_track: Some(true),



            discord_show_artist: Some(true),



            discord_show_cover: Some(true),



            discord_show_status: Some(true),



            cached_likes: None,



            cached_mixed: None,



            cached_trending: None,



            accent_color: Some("#ffffff".to_string()),



            ui_radius: Some("16px".to_string()),



            glow_intensity: Some(100),



            blur_enabled: Some(true),
            glass_blur: Some(12),
            progress_style: Some("glow".to_string()),
            users: None,



            custom_bg: None,



            custom_bg_dim: Some(85),



            ui_opacity: Some(0.75),



            mixed_updated_at: None,



            session: None,



            last_tab: Some("tab-home".to_string()),
            whisper_auto_transcribe: Some(true),
            whisper_precise: default_whisper_precise(),



        }

    }

}







#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FormattedTrack {
    #[serde(default)]
    pub id: Value,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub duration: String,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub cover: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waveform_url: Option<String>,
    #[serde(default)]
    pub liked: bool,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub genre: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag_list: Option<String>,
    #[serde(default)]
    pub permalink_url: Option<String>,
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub user_id: Option<Value>,
    #[serde(default)]
    pub user_permalink: Option<String>,
    #[serde(default)]
    pub user_avatar: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playback_count: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub likes_count: Option<u64>,
}

#[derive(Default, Serialize, Deserialize)]
struct LikesCache {
    account: Option<String>,
    tracks: Vec<FormattedTrack>,
    #[serde(default)]
    changes: HashMap<String, Vec<FormattedTrack>>,
    #[serde(default)]
    libraries: HashMap<String, Vec<FormattedTrack>>,
}

impl LikesCache {
    fn track_id(id: &Value) -> String {
        id.as_str().map(str::to_owned).unwrap_or_else(|| id.to_string())
    }

    fn visible_tracks(&self, account: &str) -> Vec<FormattedTrack> {
        let tracks = if self.account.as_deref().is_none_or(|owner| owner == account) {
            self.tracks.as_slice()
        } else {
            self.libraries.get(account).map(Vec::as_slice).unwrap_or_default()
        };
        let Some(changes) = self.changes.get(account) else {
            return tracks.to_vec();
        };
        let changed_ids: HashSet<_> = changes.iter().map(|track| Self::track_id(&track.id)).collect();
        changes.iter().filter(|track| track.liked).cloned().chain(
            tracks.iter().filter(|track| !changed_ids.contains(&Self::track_id(&track.id))).cloned()
        ).collect()
    }

    fn update_remote(&mut self, mut tracks: Vec<FormattedTrack>, account: &str, complete: bool, reconcile: bool) {
        // Absence from a remote page is never a local deletion. Apply explicit
        // unlikes before clearing confirmed changes, including on an empty page.
        if self.account.as_deref().is_some_and(|owner| owner != account) {
            let previous = self.account.take().unwrap();
            self.libraries.insert(previous, std::mem::take(&mut self.tracks));
            self.tracks = self.libraries.remove(account).unwrap_or_default();
        }
        let removed: HashSet<_> = self.changes.get(account).into_iter().flatten()
            .filter(|t| !t.liked).map(|t| Self::track_id(&t.id)).collect();
        if reconcile {
            if let Some(changes) = self.changes.get_mut(account) {
                let remote_ids: HashSet<_> = tracks.iter().map(|track| Self::track_id(&track.id)).collect();
                changes.retain(|track| {
                    let remote_liked = remote_ids.contains(&Self::track_id(&track.id));
                    if track.liked { !remote_liked } else { remote_liked || !complete }
                });
            }
        }
        self.account = Some(account.to_owned());
        tracks.append(&mut self.tracks);
        let mut seen = HashSet::new();
        tracks.retain(|t| {
            let id = Self::track_id(&t.id);
            !removed.contains(&id) && seen.insert(id)
        });
        self.tracks = tracks;
    }
}

#[cfg(test)]
#[test]
fn release_cover_uses_soundcloud_artwork() {
    let uploaded = "https://i1.sndcdn.com/artworks-album-large.jpg";
    let calculated = "https://i1.sndcdn.com/artworks-calculated-large.jpg";
    let album = |artwork| serde_json::json!({
        "artwork_url": artwork,
        "calculated_artwork_url": calculated,
    });
    assert_eq!(SoundCloudClient::format_album(&album(Value::from(uploaded))).cover, uploaded);
    assert_eq!(SoundCloudClient::format_album(&album(Value::Null)).cover, calculated);
    assert!(SoundCloudClient::format_album(&serde_json::json!({
        "artwork_url": "data:image/svg+xml,placeholder",
        "user": { "avatar_url": uploaded },
    })).cover.is_empty());
}

#[cfg(test)]
mod likes_tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn restart_preserves_last_seek_even_after_a_late_settings_write() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("config.json");
        let client = SoundCloudClient::new(&path);
        let settings = AppConfig {
            session: Some(serde_json::json!({
                "trackId": "123", "currentTime": 1.5, "savedAt": 100,
                "queue": [{"id": 123}, {"id": 456}]
            })),
            ..AppConfig::default()
        };
        client.save_config(&settings).unwrap();
        client.save_playback_position(&Value::from(123), 87.25).unwrap();
        client.save_config(&settings).unwrap();
        client.save_playback_position(&Value::from(456), 0.0).unwrap();
        drop(client);

        let restarted = SoundCloudClient::new(&path);
        let session = restarted.load_config().session.unwrap();
        assert_eq!(session["currentTime"], 87.25);
        assert_eq!(session["queue"][1]["id"], 456);
        restarted.save_playback_position(&Value::from(123), 17.5).unwrap();
        assert_eq!(SoundCloudClient::new(path).load_config().session.unwrap()["currentTime"], 17.5);
    }

    #[test]
    fn logout_invalidates_pending_login_and_late_settings() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("config.json");
        let client = SoundCloudClient::new(&path);
        let login = client.begin_login().unwrap();
        let stale = client.update_config(Some(login), |cfg| {
            cfg.user_id = Some(Value::from(42));
            cfg.oauth_token = Some("fixture".into());
            cfg.session = Some(serde_json::json!({"trackId": "123"}));
            Ok(())
        }).unwrap();
        client.logout().unwrap();
        assert!(client.update_config(Some(login), |_| panic!("late login")).is_err());
        assert!(client.save_config(&stale).is_err());
        let disk = SoundCloudClient::new(&path).load_config();
        assert!(disk.oauth_token.is_none() && disk.user_id.is_none() && disk.session.is_none());
    }

    #[test]
    fn only_latest_login_can_merge_into_current_settings() {
        let directory = tempfile::tempdir().unwrap();
        let client = SoundCloudClient::new(directory.path().join("config.json"));
        let old = client.begin_login().unwrap();
        let new = client.begin_login().unwrap();
        assert!(client.update_config(Some(old), |_| panic!("wrong login")).is_err());
        client.update_config(None, |cfg| {
            cfg.theme = Some("wine".into());
            Ok(())
        }).unwrap();
        let merged = client.update_config(Some(new), |cfg| {
            cfg.user_id = Some(Value::from(52));
            Ok(())
        }).unwrap();
        assert_eq!(merged.theme.as_deref(), Some("wine"));
    }

    fn track(id: Value, liked: bool) -> FormattedTrack {
        serde_json::from_value(serde_json::json!({ "id": id, "title": "Track", "liked": liked })).unwrap()
    }

    #[test]
    fn remote_refresh_preserves_unconfirmed_changes() {
        let mut cache = LikesCache::default();
        cache.changes.insert("account".to_string(), vec![
            track(Value::from(1), true),
            track(Value::from("2"), false),
        ]);
        cache.update_remote(vec![track(Value::from(2), true)], "account", true, true);
        let visible = cache.visible_tracks("account");
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].id, 1);
        assert!(cache.visible_tracks("other-account").is_empty());

        cache.update_remote(vec![track(Value::from("1"), true)], "account", false, true);
        assert_eq!(cache.changes["account"].len(), 1);
        cache.update_remote(vec![], "account", true, false);
        assert_eq!(cache.changes["account"].len(), 1);
        cache.update_remote(vec![], "account", true, true);
        assert!(cache.changes["account"].is_empty());
    }

    #[test]
    fn library_survives_partial_empty_and_cross_account_refreshes() {
        let mut cache = LikesCache::default();
        cache.update_remote((1..=700).map(|id| track(Value::from(id), true)).collect(), "a", true, true);
        cache.update_remote(vec![track(Value::from("1"), true)], "a", false, true);
        assert_eq!(cache.visible_tracks("a").len(), 700);
        cache.update_remote(vec![], "b", true, true);
        assert!(cache.visible_tracks("b").is_empty());
        let mut cache: LikesCache = serde_json::from_slice(&serde_json::to_vec(&cache).unwrap()).unwrap();
        assert_eq!(cache.visible_tracks("a").len(), 700);
        cache.changes.insert("a".into(), vec![track(Value::from(1), false)]);
        cache.update_remote(vec![], "a", true, true);
        assert_eq!(cache.visible_tracks("a").len(), 699);
        assert!(cache.changes["a"].is_empty());
    }

    #[tokio::test]
    async fn rate_limited_edits_survive_restart_and_only_latest_intent_is_sent() {
        let folder = std::env::temp_dir().join(format!("onyx-pending-test-{}", std::process::id()));
        fs::create_dir(&folder).unwrap();
        let path = folder.join("config.json");
        let client = SoundCloudClient::new(&path);
        let mut cfg = client.load_config();
        cfg.user_id = Some(Value::from(42));
        cfg.oauth_token = Some("test-only".into());
        client.save_raw_config(&cfg).unwrap();
        client.set_like_rate_limited(std::time::Duration::from_secs(60));
        let item = track(Value::from(7), true);
        assert!(client.toggle_like(item.clone(), true).await.unwrap().unwrap().contains("429"));
        let restarted = SoundCloudClient::new(&path);
        assert_eq!(restarted.load_local_likes().len(), 1);
        restarted.set_like_rate_limited(std::time::Duration::from_secs(60));
        assert!(restarted.toggle_like(item, false).await.unwrap().is_some());
        assert!(restarted.send_like_change(&cfg, "7", true).await.unwrap().is_none());
        assert!(restarted.retry_like_changes(&cfg).await.unwrap_err().contains("429"));
        assert!(restarted.load_local_likes().is_empty());
        let cache = restarted.load_likes_cache(&cfg).unwrap();
        assert_eq!(cache.changes["42"].len(), 1);
        assert!(!cache.changes["42"][0].liked);
        fs::remove_file(folder.join("likes-state.json")).unwrap();
        fs::remove_file(path).unwrap();
        fs::remove_dir(folder).unwrap();
    }

    #[tokio::test]
    async fn guest_like_and_unlike_survive_reload_with_a_legacy_cache() {
        let folder = std::env::temp_dir().join(format!("onyx-likes-test-{}", std::process::id()));
        fs::create_dir(&folder).unwrap();
        let config_path = folder.join("config.json");
        let legacy_path = folder.join("likes.json");
        let track = track(Value::from(1), true);
        fs::write(&legacy_path, serde_json::to_vec(&[&track]).unwrap()).unwrap();

        let client = SoundCloudClient::new(&config_path);
        assert_eq!(client.load_local_likes().len(), 1);
        assert_eq!(client.toggle_like(track.clone(), false).await.unwrap(), None);
        let restarted = SoundCloudClient::new(&config_path);
        assert!(restarted.load_local_likes().is_empty());
        assert_eq!(restarted.toggle_like(track.clone(), true).await.unwrap(), None);
        assert_eq!(SoundCloudClient::new(&config_path).load_local_likes().len(), 1);

        let state = folder.join("likes-state.json");
        fs::write(&state, b"{").unwrap();
        assert!(restarted.toggle_like(track, true).await.is_err());
        assert_eq!(fs::read(&state).unwrap(), b"{");
        fs::remove_file(legacy_path).unwrap();
        fs::remove_file(folder.join("likes-state.json")).unwrap();
        fs::remove_dir(folder).unwrap();
    }

    #[test]
    fn expired_jwt_token_is_detected_and_user_extracted() {
        // Sample token with exp=1000 (way in the past) and sub="soundcloud:users:1234567"
        let header = "eyJhbGciOiJSUzI1NiIsInR5cCI6ImF0K0pXVCJ9";
        let payload = "eyJzdWIiOiJzb3VuZGNsb3VkOnVzZXJzOjEyMzQ1NjciLCJleHAiOjEwMDB9";
        let fake_jwt = format!("{}.{}.fake_signature", header, payload);

        assert!(SoundCloudClient::is_token_expired(&fake_jwt));
        assert_eq!(SoundCloudClient::extract_user_id_from_token(&fake_jwt).as_deref(), Some("1234567"));

        // Non-JWT token is not considered expired by format
        assert!(!SoundCloudClient::is_token_expired("2-29384-12345"));
        assert_eq!(SoundCloudClient::extract_user_id_from_token("2-29384-12345"), None);
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FormattedArtist {
    pub id: Value,
    pub username: String,
    pub permalink: String,
    pub avatar_url: String,
    pub banner_url: Option<String>,
    pub followers_count: u64,
    pub track_count: u64,
    pub description: Option<String>,
    pub verified: bool,
    pub city: Option<String>,
    pub country: Option<String>,
    pub permalink_url: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FormattedAlbum {
    pub id: Value,
    pub title: String,
    pub artist: String,
    pub cover: String,
    pub track_count: usize,
    pub release_year: Option<String>,
    pub permalink_url: Option<String>,
}







// Cache of YouTube search results: "artist|title|duration_ms" -> (video_id, timestamp).
// The search step alone costs ~3s (yt-dlp process + network), so remember it per session.
static YT_SEARCH_CACHE: std::sync::OnceLock<
    std::sync::Mutex<std::collections::HashMap<String, (String, std::time::Instant)>>,
> = std::sync::OnceLock::new();

// Cache of resolved direct googlevideo audio URLs: video_id -> (url, timestamp).
// YouTube signed stream URLs live ~6h; keeping them for 2h avoids spawning yt-dlp again.
static YT_STREAM_URL_CACHE: std::sync::OnceLock<
    std::sync::Mutex<std::collections::HashMap<String, (String, std::time::Instant)>>,
> = std::sync::OnceLock::new();

static YT_VISITOR_CACHE: std::sync::OnceLock<
    std::sync::Mutex<(String, std::time::Instant)>,
> = std::sync::OnceLock::new();

static YT_HTTP_CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();

pub struct SoundCloudClient {
    http: reqwest::Client,
    config_path: PathBuf,
    config_cache: std::sync::RwLock<Option<AppConfig>>,
    like_rate_limited_until: std::sync::Mutex<Option<std::time::Instant>>,
    likes_revision: std::sync::Mutex<u64>,
    like_requests: tokio::sync::Mutex<()>,
    likes_refresh: tokio::sync::Mutex<()>,
    whisper_job: tokio::sync::Mutex<()>,
    config_write: std::sync::Mutex<u64>,
}







impl SoundCloudClient {



    pub fn http_client(&self) -> &reqwest::Client {
        &self.http
    }

    pub fn is_like_rate_limited(&self) -> bool {
        if let Ok(guard) = self.like_rate_limited_until.lock() {
            if let Some(until) = *guard {
                if std::time::Instant::now() < until {
                    return true;
                }
            }
        }
        false
    }

    pub fn set_like_rate_limited(&self, duration: std::time::Duration) {
        if let Ok(mut guard) = self.like_rate_limited_until.lock() {
            *guard = Some(std::time::Instant::now() + duration);
        }
    }







    pub fn new<P: AsRef<Path>>(config_path: P) -> Self {



        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .connect_timeout(std::time::Duration::from_secs(6))
            .timeout(std::time::Duration::from_secs(12))
            .build()
            .unwrap_or_default();



        Self {
            http,
            config_path: config_path.as_ref().to_path_buf(),
            config_cache: std::sync::RwLock::new(None),
            like_rate_limited_until: std::sync::Mutex::new(None),
            likes_revision: std::sync::Mutex::new(0),
            like_requests: tokio::sync::Mutex::new(()),
            likes_refresh: tokio::sync::Mutex::new(()),
            whisper_job: tokio::sync::Mutex::new(()),
            config_write: std::sync::Mutex::new(0),
        }



    }







    pub fn likes_path(&self) -> PathBuf {
        if let Some(parent) = self.config_path.parent() {
            parent.join("likes.json")
        } else {
            PathBuf::from("likes.json")
        }
    }

    pub fn load_local_likes(&self) -> Vec<FormattedTrack> {
        let _guard = self.likes_revision.lock().unwrap_or_else(|e| e.into_inner());
        let cfg = self.load_config();
        self.load_likes_cache(&cfg)
            .map(|cache| cache.visible_tracks(&Self::likes_account(&cfg)))
            .unwrap_or_else(|_| cfg.cached_likes.unwrap_or_default())
    }

    fn likes_account(cfg: &AppConfig) -> String {
        cfg.user_id.as_ref().filter(|id| !id.is_null())
            .or_else(|| cfg.user_profile.as_ref().and_then(|profile| profile.get("id")))
            .map(LikesCache::track_id).unwrap_or_default()
    }

    fn load_likes_cache(&self, cfg: &AppConfig) -> Result<LikesCache, String> {
        match fs::read(self.likes_path().with_file_name("likes-state.json")) {
            Ok(bytes) => return serde_json::from_slice(&bytes)
                .map_err(|e| format!("Не удалось прочитать likes-state.json. Файл сохранён без изменений: {e}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(format!("Не удалось открыть likes-state.json: {e}")),
        }
        let tracks = match fs::read(self.likes_path()) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| format!("Ошибка чтения likes.json: {e}"))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => cfg.cached_likes.clone().unwrap_or_default(),
            Err(e) => return Err(format!("Не удалось открыть likes.json: {e}")),
        };
        Ok(LikesCache { tracks, ..LikesCache::default() })
    }

    fn save_likes_cache(&self, cache: &LikesCache) -> Result<(), String> {
        let l_path = self.likes_path().with_file_name("likes-state.json");
        let temp_path = l_path.with_extension("json.tmp");
        let json = serde_json::to_vec(cache).map_err(|e| e.to_string())?;
        fs::write(&temp_path, json).and_then(|_| fs::rename(&temp_path, &l_path))
            .map_err(|e| format!("Не удалось сохранить лайки в ONYX: {e}"))
    }

    pub fn load_config(&self) -> AppConfig {
        if let Ok(guard) = self.config_cache.read() {
            if let Some(ref cached) = *guard {
                return cached.clone();
            }
        }
        let loaded = fs::read_to_string(&self.config_path)
            .ok()
            .and_then(|content| serde_json::from_str::<AppConfig>(&content).ok())
            .unwrap_or_default();
        if let Ok(mut guard) = self.config_cache.write() {
            return guard.get_or_insert(loaded).clone();
        }
        loaded
    }







    pub fn save_config(&self, cfg: &AppConfig) -> Result<(), String> {
        let _guard = self.config_write.lock().map_err(|e| e.to_string())?;
        let existing = self.load_config();
        if !Self::likes_account(cfg).is_empty() && Self::likes_account(cfg) != Self::likes_account(&existing) {
            return Err("Настройки относятся к другой учётной записи".into());
        }
        let mut to_save = cfg.clone();

        // General settings update: preserve credentials and session
        to_save.oauth_token = existing.oauth_token;
        to_save.user_id = existing.user_id;
        to_save.user_profile = existing.user_profile;
        if to_save.cached_likes.as_ref().map(|l| l.is_empty()).unwrap_or(true) && existing.cached_likes.as_ref().map(|l| !l.is_empty()).unwrap_or(false) {
            to_save.cached_likes = existing.cached_likes;
        }
        if to_save.cached_mixed.is_none() && existing.cached_mixed.is_some() {
            to_save.cached_mixed = existing.cached_mixed;
        }
        if to_save.cached_trending.is_none() && existing.cached_trending.is_some() {
            to_save.cached_trending = existing.cached_trending;
        }
        let session_time = |session: &Option<Value>| {
            session.as_ref().and_then(|s| s.get("savedAt")).and_then(Value::as_u64).unwrap_or(0)
        };
        if to_save.session.is_none() || session_time(&existing.session) > session_time(&to_save.session) {
            to_save.session = existing.session;
        }
        if to_save.last_tab.is_none() && existing.last_tab.is_some() {
            to_save.last_tab = existing.last_tab;
        }

        self.write_config_file(&to_save)
    }

    #[cfg(target_os = "linux")]
    pub fn save_playback_position(&self, track_id: &Value, position: f64) -> Result<(), String> {
        if track_id.is_null() || !position.is_finite() || position < 0.0 {
            return Ok(());
        }
        let _guard = self.config_write.lock().map_err(|e| e.to_string())?;
        let mut cfg = self.load_config();
        let Some(session) = cfg.session.as_mut().and_then(Value::as_object_mut) else {
            return Ok(());
        };
        let id = session.get("trackId").or_else(|| session.get("track")?.get("id"));
        if id.map(LikesCache::track_id) != Some(LikesCache::track_id(track_id)) {
            return Ok(());
        }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?.as_millis() as u64;
        session.insert("currentTime".into(), Value::from(position));
        session.insert("savedAt".into(), Value::from(now));
        self.write_config_file(&cfg)
    }

    // Serialize read-modify-write with settings saves. The counter invalidates
    // pending login requests when another login or logout supersedes them.
    fn begin_login(&self) -> Result<u64, String> {
        let mut revision = self.config_write.lock().map_err(|e| e.to_string())?;
        *revision += 1;
        Ok(*revision)
    }

    fn update_config(&self, login: Option<u64>, change: impl FnOnce(&mut AppConfig) -> Result<(), String>) -> Result<AppConfig, String> {
        let revision = self.config_write.lock().map_err(|e| e.to_string())?;
        if login.is_some_and(|id| id != *revision) {
            return Err("Вход отменён".into());
        }
        let mut current = self.load_config();
        change(&mut current)?;
        self.write_config_file(&current)?;
        Ok(current)
    }

    pub fn logout(&self) -> Result<(), String> {
        let mut revision = self.config_write.lock().map_err(|e| e.to_string())?;
        *revision += 1;
        let mut cfg = self.load_config();
        cfg.oauth_token = None;
        cfg.user_id = None;
        cfg.user_profile = None;
        cfg.cached_likes = Some(Vec::new());
        cfg.cached_mixed = None;
        cfg.mixed_updated_at = None;
        cfg.session = None;
        cfg.last_tab = Some("tab-home".into());
        self.write_config_file(&cfg)
    }

    #[cfg(test)]
    pub fn save_raw_config(&self, cfg: &AppConfig) -> Result<(), String> {
        let _guard = self.config_write.lock().map_err(|e| e.to_string())?;
        self.write_config_file(cfg)
    }

    fn write_config_file(&self, cfg: &AppConfig) -> Result<(), String> {
        use std::io::{BufWriter, Write};
        let directory = self
            .config_path
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut staged = tempfile::Builder::new()
            .prefix(".onyx-config-")
            .tempfile_in(directory)
            .map_err(|e| e.to_string())?;
        {
            let mut writer = BufWriter::new(staged.as_file_mut());
            serde_json::to_writer(&mut writer, cfg).map_err(|e| e.to_string())?;
            writer.flush().map_err(|e| e.to_string())?;
        }
        staged.persist(&self.config_path).map_err(|e| e.error.to_string())?;
        if let Ok(mut guard) = self.config_cache.write() {
            *guard = Some(cfg.clone());
        }
        Ok(())
    }







    fn decode_base64url(s: &str) -> Option<Vec<u8>> {
        let mut table = [255u8; 256];
        for (i, &b) in b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_".iter().enumerate() {
            table[b as usize] = i as u8;
        }
        table[b'+' as usize] = 62;
        table[b'/' as usize] = 63;

        let clean = s.trim_end_matches('=');
        let mut bytes = Vec::with_capacity(clean.len() * 3 / 4);
        let mut buf = 0u32;
        let mut bits = 0;
        for &b in clean.as_bytes() {
            let val = table[b as usize];
            if val == 255 { return None; }
            buf = (buf << 6) | (val as u32);
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                bytes.push((buf >> bits) as u8);
            }
        }
        Some(bytes)
    }

    pub fn is_token_expired(token: &str) -> bool {
        let clean = token.trim().strip_prefix("OAuth ").or_else(|| token.trim().strip_prefix("Bearer ")).unwrap_or(token.trim());
        let mut parts = clean.split('.');
        let _header = parts.next();
        if let Some(payload_b64) = parts.next() {
            if parts.next().is_some() {
                if let Some(bytes) = Self::decode_base64url(payload_b64) {
                    if let Ok(val) = serde_json::from_slice::<Value>(&bytes) {
                        if let Some(exp) = val.get("exp").and_then(|v| v.as_i64()) {
                            let now = std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map(|d| d.as_secs() as i64)
                                .unwrap_or(0);
                            return now >= exp;
                        }
                    }
                }
            }
        }
        false
    }

    pub fn extract_user_id_from_token(token: &str) -> Option<String> {
        let clean = token.trim().strip_prefix("OAuth ").or_else(|| token.trim().strip_prefix("Bearer ")).unwrap_or(token.trim());
        let mut parts = clean.split('.');
        let _header = parts.next();
        let payload_b64 = parts.next()?;
        parts.next()?;
        let bytes = Self::decode_base64url(payload_b64)?;
        let val: Value = serde_json::from_slice(&bytes).ok()?;
        let sub = val.get("sub").and_then(|v| v.as_str())?;
        let uid = sub.rsplit(':').next()?;
        if !uid.is_empty() && uid.chars().all(|c| c.is_ascii_digit()) {
            Some(uid.to_string())
        } else {
            None
        }
    }

    fn auth_header(&self, cfg: &AppConfig) -> Option<String> {
        cfg.oauth_token.as_ref().and_then(|t| {
            let trimmed = t.trim().trim_matches(&['"', '\''][..]).trim();
            if trimmed.is_empty() || Self::is_token_expired(trimmed) {
                None
            } else if trimmed.starts_with("OAuth ") || trimmed.starts_with("Bearer ") {
                let parts: Vec<&str> = trimmed.splitn(2, ' ').collect();
                if parts.len() == 2 {
                    let scheme = parts[0];
                    let raw_token = parts[1].trim().trim_matches(&['"', '\''][..]).trim();
                    Some(format!("{} {}", scheme, raw_token))
                } else {
                    Some(trimmed.to_string())
                }
            } else {
                Some(format!("OAuth {}", trimmed))
            }
        })
    }

    pub async fn ensure_active_user(&self) -> Result<(i64, String), String> {
        let cfg = self.load_config();
        let token = self.auth_header(&cfg).ok_or("Not logged in")?;
        let client_id = self.get_client_id().await;

        if let Some(ref uid_val) = cfg.user_id {
            if let Some(n) = uid_val.as_i64() {
                if n > 0 && n != 1000000 {
                    return Ok((n, token));
                }
            } else if let Some(s) = uid_val.as_str() {
                if let Ok(n) = s.parse::<i64>() {
                    if n > 0 && n != 1000000 {
                        return Ok((n, token));
                    }
                }
            }
        }

        let me_url = format!("https://api-v2.soundcloud.com/me?client_id={}", client_id);
        let res = self.http.get(&me_url)
            .header("Authorization", &token)
            .header("User-Agent", USER_AGENT)
            .header("Origin", "https://soundcloud.com")
            .header("Referer", "https://soundcloud.com/")
            .header("Accept", "application/json, text/javascript, */*; q=0.01")
            .send()
            .await
            .map_err(|e| format!("Failed to reach SoundCloud /me: {}", e))?;

        if !res.status().is_success() {
            return Err(format!("SoundCloud /me returned HTTP {}", res.status()));
        }

        let user_val: Value = res.json().await.map_err(|e| format!("Failed to parse /me: {}", e))?;
        let numeric_id = user_val.get("id")
            .and_then(|v| v.as_i64())
            .ok_or_else(|| "SoundCloud /me response does not contain numeric user id".to_string())?;

        self.update_config(None, |current| {
            if current.oauth_token != cfg.oauth_token || current.user_id != cfg.user_id {
                return Err("Аккаунт изменился".into());
            }
            current.user_id = Some(Value::from(numeric_id));
            current.user_profile = Some(user_val);
            Ok(())
        })?;

        Ok((numeric_id, token))
    }

    // Only replay explicit edits. A cached track alone is never permission
    // to re-like it on SoundCloud.
    async fn retry_like_changes(&self, cfg: &AppConfig) -> Result<(), String> {
        let account = Self::likes_account(cfg);
        if account.is_empty() { return Ok(()); }
        let pending = {
            let _guard = self.likes_revision.lock().unwrap_or_else(|e| e.into_inner());
            self.load_likes_cache(cfg)?.changes.remove(&account).unwrap_or_default()
        };
        let mut sent = 0;
        for change in pending.iter().rev() {
            let id = LikesCache::track_id(&change.id);
            if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) { continue; }
            if sent >= 10 {
                return Err("Остальные изменения сохранены в очереди".into());
            }
            if sent > 0 {
                tokio::time::sleep(std::time::Duration::from_millis(600)).await;
            }
            if let Some(reason) = self.send_like_change(cfg, &id, change.liked).await? {
                return Err(reason);
            }
            sent += 1;
        }
        Ok(())
    }

    pub async fn refresh_dynamic_client_id(&self) -> Option<String> {



        let res = self.http.get("https://soundcloud.com")



            .header("User-Agent", USER_AGENT)



            .send().await.ok()?;



        let html = res.text().await.ok()?;



        let key = r#""hydratable":"apiClient""#;



        let idx = html.find(key)?;



        let slice = &html[idx..];



        let id_marker = r#""id":""#;



        let id_start = slice.find(id_marker)? + id_marker.len();



        let rest = &slice[id_start..];



        let id_end = rest.find('"')?;



        let id = rest[..id_end].to_string();



        if id.len() > 10 {



            let _ = self.update_config(None, |current| {
                current.client_id = Some(id.clone());
                Ok(())
            });
            Some(id)



        } else {



            None



        }



    }







    pub async fn get_client_id(&self) -> String {
        self.client_id_from_config(&self.load_config()).await
    }

    async fn client_id_from_config(&self, cfg: &AppConfig) -> String {
        if let Some(ref cid) = cfg.client_id {



            if cid.len() > 10 && cid != "dbe62de186a100fbdf5bcab837fcfbc2" && cid != "3GKD969NJWD1eB6gvQJN0GnueYbcWszv" {



                return cid.clone();



            }



        }



        if let Some(dyn_id) = self.refresh_dynamic_client_id().await {



            return dyn_id;



        }



        cfg.client_id.clone().unwrap_or_else(|| DEFAULT_CLIENT_ID.to_string())



    }







    pub async fn get_profile(&self) -> Result<Value, String> {



        let cfg = self.load_config();



        let token_opt = self.auth_header(&cfg);



        let client_id = self.get_client_id().await;







        let (url, has_auth) = if let Some(ref _t) = token_opt {
            (format!("https://api-v2.soundcloud.com/me?client_id={}", client_id), true)
        } else if let Some(ref uid) = cfg.user_id {
            let uid_str = if let Some(n) = uid.as_i64() {
                n.to_string()
            } else if let Some(s) = uid.as_str() {
                s.to_string()
            } else {
                uid.to_string().trim_matches('"').to_string()
            };

            if uid_str.is_empty() {
                return Err("No user configured".to_string());
            }

            (format!("https://api-v2.soundcloud.com/users/{}?client_id={}", uid_str, client_id), false)
        } else if let Some(ref raw_tok) = cfg.oauth_token {
            if let Some(uid_str) = Self::extract_user_id_from_token(raw_tok) {
                (format!("https://api-v2.soundcloud.com/users/{}?client_id={}", uid_str, client_id), false)
            } else {
                return Err("No oauth token or user configured".to_string());
            }
        } else {
            return Err("No oauth token or user configured".to_string());
        };

        let mut req = self
            .http
            .get(&url)
            .header("User-Agent", USER_AGENT)
            .header("Accept", "application/json");

        if has_auth {
            if let Some(tok) = token_opt {
                req = req.header("Authorization", tok);
            }
        }

        let mut res = req
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if res.status() == reqwest::StatusCode::UNAUTHORIZED && has_auth {
            // /me rejected with 401: fall back to public /users/{id}
            let fallback_uid = cfg.user_id.as_ref().and_then(|u| {
                if let Some(n) = u.as_i64() { Some(n.to_string()) }
                else { u.as_str().map(str::to_owned) }
            }).or_else(|| cfg.oauth_token.as_ref().and_then(|t| Self::extract_user_id_from_token(t)));

            if let Some(uid_str) = fallback_uid {
                let fallback_url = format!("https://api-v2.soundcloud.com/users/{}?client_id={}", uid_str, client_id);
                if let Ok(r) = self.http.get(&fallback_url).header("User-Agent", USER_AGENT).header("Accept", "application/json").send().await {
                    if r.status().is_success() {
                        res = r;
                    }
                }
            }
        }

        if res.status().is_success() {
            let data: Value = res.json().await.map_err(|e| e.to_string())?;
            self.update_config(None, |current| {
                if current.oauth_token != cfg.oauth_token || current.user_id != cfg.user_id {
                    return Err("Аккаунт изменился".into());
                }
                current.user_id = data.get("id").cloned();
                current.user_profile = Some(data.clone());
                Ok(())
            })?;
            Ok(data)
        } else if let Some(ref prof) = cfg.user_profile {
            Ok(prof.clone())
        } else {
            Err(format!("Profile request failed: HTTP {}", res.status()))
        }



    }







    pub fn format_track(t: &Value, is_liked: bool) -> FormattedTrack {



        let id = t.get("id").cloned().unwrap_or(Value::Null);



        let title = t.get("title").and_then(|v| v.as_str()).unwrap_or("Unknown").to_string();



        let uploader = t.get("user")
            .and_then(|u| u.get("username"))
            .and_then(|v| v.as_str())
            .unwrap_or("Unknown Artist")
            .to_string();

        let pub_artist = t.get("publisher_metadata")
            .and_then(|p| p.get("artist"))
            .and_then(|v| v.as_str())
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());

        let artist = pub_artist.unwrap_or(uploader);







        let mut artwork = t.get("artwork_url")



            .and_then(|v| v.as_str())



            .or_else(|| t.get("user").and_then(|u| u.get("avatar_url")).and_then(|v| v.as_str()))



            .unwrap_or("")



            .to_string();







        if artwork.contains("large.jpg") {



            artwork = artwork.replace("large.jpg", "t500x500.jpg");



        }



        if artwork.is_empty() {



            artwork = "https://images.unsplash.com/photo-1518709268805-4e9042af9f23?w=300".to_string();



        }







        let duration_ms = t.get("duration").and_then(|v| v.as_u64()).unwrap_or(0);



        let mins = duration_ms / 60000;



        let secs = (duration_ms % 60000) / 1000;



        let duration = format!("{}:{:02}", mins, secs);







        let liked = is_liked || t.get("user_favorite").and_then(|v| v.as_bool()).unwrap_or(false);



        let description = t.get("description").and_then(|v| v.as_str()).map(|s| s.to_string());



        let genre = t.get("genre").and_then(|v| v.as_str()).map(|s| s.to_string());



        let permalink_url = t.get("permalink_url").and_then(|v| v.as_str()).map(|s| s.to_string());







        let user_id = t.get("user").and_then(|u| u.get("id")).cloned();
        let user_permalink = t.get("user").and_then(|u| u.get("permalink")).and_then(|v| v.as_str()).map(|s| s.to_string());
        let user_avatar = t.get("user").and_then(|u| u.get("avatar_url")).and_then(|v| v.as_str()).map(|s| s.to_string());

        FormattedTrack {
            id,
            title,
            artist,
            duration,
            duration_ms,
            cover: artwork,
            waveform_url: t.get("waveform_url").and_then(Value::as_str).map(str::to_owned),
            liked,
            description,
            genre,
            tag_list: t.get("tag_list").and_then(Value::as_str).filter(|tags| !tags.is_empty()).map(str::to_owned),
            permalink_url,
            provider: Some("soundcloud".to_string()),
            user_id,
            user_permalink,
            user_avatar,
            created_at: t.get("created_at").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_owned),
            playback_count: t.get("playback_count").and_then(Value::as_u64),
            likes_count: t.get("likes_count").and_then(Value::as_u64),
        }



    }


    pub fn lyrics_cache_dir(&self) -> PathBuf {
        let dir = self.config_path.parent().unwrap_or(Path::new(".")).join("lyrics_cache");
        let _ = fs::create_dir_all(&dir);
        dir
    }

    pub fn find_whisper_candidates() -> Vec<PathBuf> {
        let mut out = Vec::new();
        let mut push_unique = |p: PathBuf| {
            if p.is_file() && !out.contains(&p) {
                out.push(p);
            }
        };

        #[cfg(windows)]
        {
            // 1. Prefer CUDA binary first if present (fast even for compact models on NVIDIA GPUs)
            let cuda_rel = Path::new("whisper").join("cuda").join("whisper-cli.exe");
            if let Ok(exe) = std::env::current_exe() {
                if let Some(dir) = exe.parent() {
                    push_unique(dir.join(&cuda_rel));
                }
            }
            push_unique(Path::new(r"F:\Soundcloud").join(&cuda_rel));
            if let Ok(appdata) = std::env::var("APPDATA") {
                push_unique(PathBuf::from(appdata).join("com.onyx.player").join(&cuda_rel));
            }

            // 2. CPU fallbacks
            if let Ok(exe) = std::env::current_exe() {
                if let Some(dir) = exe.parent() {
                    for name in &["whisper-cli.exe", "whisper.exe"] {
                        push_unique(dir.join(name));
                        push_unique(dir.join("whisper").join(name));
                    }
                }
            }
            for name in &["whisper-cli.exe", "whisper.exe"] {
                push_unique(PathBuf::from(r"F:\Soundcloud").join(name));
                push_unique(PathBuf::from(r"F:\Soundcloud\whisper").join(name));
            }
            if let Ok(appdata) = std::env::var("APPDATA") {
                let base = PathBuf::from(appdata).join("com.onyx.player").join("whisper");
                for name in &["whisper-cli.exe", "whisper.exe"] {
                    push_unique(base.join(name));
                }
            }
        }
        #[cfg(not(windows))]
        {
            const NAMES: [&str; 3] = ["whisper-cli", "whisper", "whisper-cpp"];
            if let Ok(exe) = std::env::current_exe() {
                if let Some(dir) = exe.parent() {
                    for name in &NAMES {
                        push_unique(dir.join(name));
                        push_unique(dir.join("whisper").join(name));
                    }
                }
            }
            if let Ok(xdg_data) = std::env::var("XDG_DATA_HOME") {
                let base = PathBuf::from(xdg_data).join("onyx").join("whisper");
                for name in &NAMES {
                    push_unique(base.join(name));
                }
            }
            if let Ok(home) = std::env::var("HOME") {
                let home_path = PathBuf::from(&home);
                for name in &NAMES {
                    push_unique(home_path.join(".local").join("bin").join(name));
                    push_unique(home_path.join(".local").join("share").join("onyx").join("whisper").join(name));
                    push_unique(home_path.join(".config").join("onyx").join("whisper").join(name));
                    push_unique(home_path.join(".config").join("com.onyx.player").join("whisper").join(name));
                }
            }
            if let Some(path_var) = std::env::var_os("PATH") {
                for dir in std::env::split_paths(&path_var) {
                    for name in &NAMES {
                        push_unique(dir.join(name));
                    }
                }
            }
            for dir in &["/usr/local/bin", "/usr/bin"] {
                for name in &NAMES {
                    push_unique(Path::new(dir).join(name));
                }
            }
        }
        out
    }

    pub fn find_whisper(_precise: bool) -> Option<PathBuf> {
        Self::find_whisper_candidates().into_iter().next()
    }

    fn model_search_paths(filename: &str, config_dir: Option<&Path>) -> Vec<PathBuf> {
        let mut candidates = Vec::new();
        let mut push_unique = |p: PathBuf| {
            if !candidates.contains(&p) {
                candidates.push(p);
            }
        };
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                push_unique(dir.join(filename));
                push_unique(dir.join("models").join(filename));
                push_unique(dir.join("whisper").join(filename));
            }
        }
        #[cfg(windows)]
        {
            push_unique(PathBuf::from(r"F:\Soundcloud\models").join(filename));
            push_unique(PathBuf::from(r"F:\Soundcloud").join(filename));
            if let Ok(appdata) = std::env::var("APPDATA") {
                push_unique(PathBuf::from(appdata).join("com.onyx.player").join("models").join(filename));
            }
        }
        #[cfg(not(windows))]
        {
            if let Ok(xdg_data) = std::env::var("XDG_DATA_HOME") {
                push_unique(PathBuf::from(xdg_data).join("onyx").join("models").join(filename));
            }
            if let Ok(home) = std::env::var("HOME") {
                let home_path = PathBuf::from(home);
                push_unique(home_path.join(".local").join("share").join("onyx").join("models").join(filename));
                push_unique(home_path.join(".config").join("onyx").join("models").join(filename));
                push_unique(home_path.join(".config").join("com.onyx.player").join("models").join(filename));
            }
            push_unique(PathBuf::from("/usr/local/share/whisper").join(filename));
            push_unique(PathBuf::from("/usr/share/whisper").join(filename));
        }
        if let Some(cfg) = config_dir {
            push_unique(cfg.join("models").join(filename));
        }
        candidates
    }

    pub fn find_whisper_model() -> Option<PathBuf> {
        let model_names = [
            "ggml-base-q5_1.bin",
            "ggml-base.bin",
            "ggml-small-q5_1.bin",
            "ggml-small.bin",
            "ggml-tiny.bin",
        ];
        for name in &model_names {
            if let Some(path) = Self::model_search_paths(name, None).into_iter().find(|p| p.is_file()) {
                return Some(path);
            }
        }
        None
    }

    pub fn find_ffmpeg() -> Option<PathBuf> {
        #[cfg(not(windows))]
        {
            if let Ok(exe) = std::env::current_exe() {
                if let Some(dir) = exe.parent() {
                    let cand = dir.join("ffmpeg");
                    if cand.is_file() { return Some(cand); }
                    let cand_sub = dir.join("whisper").join("ffmpeg");
                    if cand_sub.is_file() { return Some(cand_sub); }
                }
            }
            if let Some(path_var) = std::env::var_os("PATH") {
                for dir in std::env::split_paths(&path_var) {
                    let cand = dir.join("ffmpeg");
                    if cand.is_file() { return Some(cand); }
                }
            }
            for dir in &["/usr/local/bin", "/usr/bin"] {
                let cand = Path::new(dir).join("ffmpeg");
                if cand.is_file() { return Some(cand); }
            }
        }
        #[cfg(windows)]
        {
            if let Ok(exe) = std::env::current_exe() {
                if let Some(dir) = exe.parent() {
                    let cand = dir.join("ffmpeg.exe");
                    if cand.exists() { return Some(cand); }
                    let cand_sub = dir.join("whisper").join("ffmpeg.exe");
                    if cand_sub.exists() { return Some(cand_sub); }
                }
            }
            let cand_f = PathBuf::from(r"F:\Soundcloud\whisper\ffmpeg.exe");
            if cand_f.exists() { return Some(cand_f); }
            let cand_f2 = PathBuf::from(r"F:\Soundcloud\ffmpeg.exe");
            if cand_f2.exists() { return Some(cand_f2); }

            if let Ok(p) = std::env::var("LOCALAPPDATA") {
                let win_get = PathBuf::from(p).join("Microsoft").join("WinGet").join("Packages");
                if win_get.exists() {
                    if let Ok(entries) = std::fs::read_dir(&win_get) {
                        for entry in entries.flatten() {
                            let path = entry.path();
                            if path.is_dir() {
                                let fname = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                                if fname.contains("FFmpeg") {
                                    let c1 = path.join("ffmpeg.exe");
                                    if c1.exists() { return Some(c1); }
                                    let c2 = path.join("bin").join("ffmpeg.exe");
                                    if c2.exists() { return Some(c2); }
                                    if let Ok(subs) = std::fs::read_dir(&path) {
                                        for sub in subs.flatten() {
                                            let c3 = sub.path().join("bin").join("ffmpeg.exe");
                                            if c3.exists() { return Some(c3); }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        None
    }

    pub async fn ensure_whisper_model(&self) -> Result<PathBuf, String> {
        let cfg_dir = self.config_path.parent();
        for name in ["ggml-base-q5_1.bin", "ggml-base.bin", "ggml-small-q5_1.bin", "ggml-small.bin"] {
            if let Some(path) = Self::model_search_paths(name, cfg_dir).into_iter().find(|p| p.is_file()) {
                return Ok(path);
            }
        }
        match self.ensure_whisper_model_named(FAST_WHISPER_MODEL).await {
            Ok(path) => Ok(path),
            Err(err) => {
                if let Some(tiny) = Self::model_search_paths("ggml-tiny.bin", cfg_dir).into_iter().find(|p| p.is_file()) {
                    Ok(tiny)
                } else {
                    Err(err)
                }
            }
        }
    }

    async fn download_model_file(&self, filename: &str, url: &str, expected_size: Option<u64>, timeout_secs: u64) -> Result<PathBuf, String> {
        let cfg_dir = self.config_path.parent();
        let base_dir = cfg_dir.unwrap_or(Path::new(".")).join("models");
        let target = base_dir.join(filename);
        if let Some(path) = Self::model_search_paths(filename, cfg_dir).into_iter().find(|path| {
            path.metadata().is_ok_and(|meta| meta.is_file() && expected_size.unwrap_or(meta.len()) == meta.len())
        }) {
            return Ok(path);
        }

        fs::create_dir_all(&base_dir).map_err(|e| format!("Не удалось создать папку моделей Whisper: {}", e))?;
        let mut response = self.http.get(url)
            .timeout(std::time::Duration::from_secs(timeout_secs))
            .send().await.and_then(reqwest::Response::error_for_status)
            .map_err(|e| format!("Не удалось скачать модель {}: {}", filename, e))?;
        let content_len = expected_size.or(response.content_length());
        let (file, staged_path) = tempfile::NamedTempFile::new_in(&base_dir)
            .map_err(|e| format!("Не удалось создать временный файл модели: {}", e))?.into_parts();
        let mut file = tokio::fs::File::from_std(file);
        let mut written = 0_u64;
        while let Some(chunk) = response.chunk().await.map_err(|e| format!("Загрузка модели прервана: {}", e))? {
            file.write_all(&chunk).await.map_err(|e| format!("Не удалось записать модель: {}", e))?;
            written += chunk.len() as u64;
        }
        if written == 0 || content_len.is_some_and(|size| size != written) {
            return Err(format!("Модель {} загружена не полностью", filename));
        }
        file.flush().await.map_err(|e| format!("Не удалось завершить запись модели: {}", e))?;
        drop(file);
        staged_path.persist(&target).map_err(|e| format!("Не удалось сохранить модель: {}", e))?;
        Ok(target)
    }

    async fn ensure_whisper_model_named(&self, model_name: &str) -> Result<PathBuf, String> {
        let filename = format!("ggml-{}.bin", model_name);
        let model_size = match model_name {
            PRECISE_WHISPER_MODEL => Some(PRECISE_WHISPER_MODEL_SIZE),
            FAST_WHISPER_MODEL => Some(FAST_WHISPER_MODEL_SIZE),
            _ => None,
        };
        let url = format!("https://huggingface.co/ggerganov/whisper.cpp/resolve/main/{}?download=true", filename);
        self.download_model_file(&filename, &url, model_size, 1800).await
    }

    async fn ensure_silero_vad_model(&self) -> Option<PathBuf> {
        let url = format!("https://huggingface.co/ggml-org/whisper-vad/resolve/main/{}?download=true", SILERO_VAD_MODEL_FILE);
        self.download_model_file(SILERO_VAD_MODEL_FILE, &url, Some(SILERO_VAD_MODEL_SIZE), 45).await.ok()
    }

    async fn whisper_supports_vad(exe: &Path) -> bool {
        let mut cmd = tokio::process::Command::new(exe);
        cmd.kill_on_drop(true).arg("--help");
        #[cfg(windows)]
        cmd.creation_flags(0x08000000);
        let Ok(Ok(out)) = tokio::time::timeout(std::time::Duration::from_secs(5), cmd.output()).await else {
            return false;
        };
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        stdout.contains("--vad") || stderr.contains("--vad")
    }

    fn dtw_preset_for_model(model_path: &Path) -> Option<&'static str> {
        let name = model_path.file_name()?.to_string_lossy().to_lowercase();
        if name.contains("large-v3-turbo") {
            Some("large.v3.turbo")
        } else if name.contains("small") {
            Some("small")
        } else if name.contains("base") {
            Some("base")
        } else if name.contains("tiny") {
            Some("tiny")
        } else {
            None
        }
    }

    fn infer_whisper_language_and_prompt(title: Option<&str>, artist: Option<&str>, prompt: Option<&str>) -> (&'static str, Option<String>) {
        let check_cyrillic_script = |text: &str| -> (usize, usize, bool, bool) {
            let mut cyr = 0usize;
            let mut lat = 0usize;
            let mut has_uk_specific = false;
            let mut has_other_cyrillic = false;
            for ch in text.chars() {
                if ('\u{0400}'..='\u{04FF}').contains(&ch) {
                    cyr += 1;
                    if matches!(ch, 'і' | 'ї' | 'є' | 'ґ' | 'І' | 'Ї' | 'Є' | 'Ґ') {
                        has_uk_specific = true;
                    } else if matches!(
                        ch,
                        'ў' | 'Ў' | 'ј' | 'Ј' | 'љ' | 'Љ' | 'њ' | 'Њ' | 'ћ' | 'Ћ' | 'ђ' | 'Ђ'
                            | 'џ' | 'Џ' | 'ә' | 'Ә' | 'ғ' | 'Ғ' | 'қ' | 'Қ' | 'ң' | 'Ң'
                            | 'ө' | 'Ө' | 'ұ' | 'Ұ' | 'ү' | 'Ү' | 'һ' | 'Һ'
                    ) {
                        has_other_cyrillic = true;
                    }
                } else if ch.is_ascii_alphabetic() {
                    lat += 1;
                }
            }
            (cyr, lat, has_uk_specific, has_other_cyrillic)
        };

        let detect_lang = |cyr: usize, lat: usize, has_uk_specific: bool, has_other_cyrillic: bool, min_cyr: usize| -> &'static str {
            if cyr >= min_cyr && cyr > lat {
                if has_uk_specific {
                    "uk"
                } else if !has_other_cyrillic {
                    "ru"
                } else {
                    "auto"
                }
            } else {
                "auto"
            }
        };

        if let Some(raw_lyrics) = prompt.map(str::trim).filter(|p| p.chars().count() >= 20) {
            let mut clean_lines = Vec::new();
            let mut char_len = 0usize;
            for line in raw_lyrics.lines() {
                let l = line.trim();
                if l.is_empty() || (l.starts_with('[') && l.ends_with(']')) {
                    continue;
                }
                clean_lines.push(l);
                char_len += l.chars().count() + 1;
                if char_len >= 240 {
                    break;
                }
            }
            let joined = clean_lines.join(" ");
            let snippet: String = joined.chars().take(240).collect();
            let (cyr, lat, has_uk_specific, has_other_cyrillic) = check_cyrillic_script(raw_lyrics);
            let lang = detect_lang(cyr, lat, has_uk_specific, has_other_cyrillic, 6);
            return (lang, (!snippet.is_empty()).then_some(snippet));
        }

        let meta = format!("{} {}", title.unwrap_or(""), artist.unwrap_or(""));
        let (cyr, lat, has_uk_specific, has_other_cyrillic) = check_cyrillic_script(&meta);
        (detect_lang(cyr, lat, has_uk_specific, has_other_cyrillic, 3), None)
    }

    fn whisper_has_lyric_words(text: &str) -> bool {
        let label = text.trim().trim_matches(|c: char| c.is_whitespace() || "[]()♪♫«»\"'.,!?…".contains(c));
        if !label.chars().any(char::is_alphanumeric) {
            return false;
        }
        let lower = label.to_lowercase();
        let is_noise = matches!(
            lower.as_str(),
            "music" | "instrumental" | "background music" | "музыка" | "инструментал"
                | "аплодисменты" | "апплодисменты" | "applause" | "singing" | "пение"
                | "bell" | "laughter" | "смех" | "sigh" | "вздох" | "тишина" | "silence"
        ) || lower.contains("субтитр")
          || lower.contains("subtitl")
          || lower.contains("dimator")
          || lower.contains("дима торжок")
          || lower.contains("диматор")
          || lower.contains("корректор")
          || lower.contains("подогнал")
          || lower.contains("симон")
          || lower.contains("семкин")
          || lower.contains("семецкая")
          || lower.contains("синецкая")
          || lower.contains("сухиашвили")
          || lower.contains("кулакова")
          || lower.contains("егорова")
          || lower.contains("community.org")
          || lower.contains("opensubtitles")
          || lower.contains("amara.org")
          || lower.contains("редактор")
          || lower.contains("перевод")
          || lower.contains("подписывайтесь")
          || lower.contains("ставьте лайк")
          || lower.contains("приятного просмотра")
          || lower.contains("продолжение следует")
          || lower.contains("to be continued")
          || lower.contains("thank you for watching")
          || lower.contains("thanks for watching")
          || lower.contains("благодарю за просмотр")
          || lower.contains("спасибо за просмотр");
        !is_noise
    }

    fn whisper_line_text(line: &str) -> String {
        let text = line.split_once(']').map(|(_, text)| text).unwrap_or(line);
        let mut parts = text.split('<');
        let mut plain = parts.next().unwrap_or_default().to_string();
        for part in parts {
            plain.push_str(part.split_once('>').map(|(_, word)| word).unwrap_or(part));
        }
        plain
    }

    fn clean_whisper_lrc(lrc: &str) -> String {
        lrc.lines()
            .filter(|line| Self::whisper_has_lyric_words(&Self::whisper_line_text(line)))
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn normalize_lyric_line_key(line: &str) -> String {
        line.split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    }

    fn whisper_output_is_low_quality(lrc: &str, audio_seconds: f64) -> bool {
        let lines = lrc.lines()
            .map(Self::whisper_line_text)
            .filter(|line| Self::whisper_has_lyric_words(line))
            .collect::<Vec<_>>();
        let normalized = lines.iter()
            .map(|line| Self::normalize_lyric_line_key(line))
            .collect::<Vec<_>>();
        if normalized.iter().any(|line| line.starts_with("this is a production of the u s department of"))
            || (2..=3).any(|period| normalized.len() >= period * 5
                && normalized.iter().skip(period).zip(&normalized).all(|(line, previous)| line == previous))
        {
            return true;
        }
        let words = lines.iter()
            .flat_map(|line| line.split_whitespace())
            .filter(|word| word.chars().any(char::is_alphanumeric))
            .count();
        let min_words = if audio_seconds >= 40.0 { ((audio_seconds / 12.0) as usize).max(8) } else { 3 };
        if words < min_words.max(3) || lines.len() < 2 {
            return true;
        }
        let mut run = 0;
        let mut longest = 0;
        let mut previous = "";
        for line in &normalized {
            run = if line == previous { run + 1 } else { 1 };
            longest = longest.max(run);
            previous = line;
        }
        if (longest >= 3 && longest == normalized.len())
            || (longest >= 8 && longest * 2 >= normalized.len())
        {
            return true;
        }
        let unique_words = normalized.iter().flat_map(|line| line.split_whitespace())
            .collect::<std::collections::HashSet<_>>();
        words >= 8 && unique_words.len() < 4
    }

    fn clustered_word_times(words: &[(String, u64, u64, f64)]) -> bool {
        let clustered = words.windows(2)
            .filter(|pair| pair[1].1.saturating_sub(pair[0].1) < 6).count();
        clustered >= 3 && clustered * 5 >= words.len()
    }

    pub async fn transcribe_audio_stream(
        &self,
        track_id: &str,
        stream_url: &str,
        precise: bool,
        title: Option<&str>,
        artist: Option<&str>,
        prompt: Option<&str>,
    ) -> Result<Value, String> {
        let clean_id: String = track_id.chars().filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-').collect();
        if clean_id.is_empty() {
            return Err("Invalid track id".to_string());
        }

        let reference = prompt.map(str::trim).filter(|p| p.chars().count() >= 20);
        // Serialize decoding and check the cache again for queued requests.
        let _job = self.whisper_job.lock().await;
        let cache_dir = self.lyrics_cache_dir();
        let model_key = if precise { "large-v3-turbo-q5" } else { "base-q5" };
        let reference_key = reference.map_or_else(String::new, |text| {
            use std::hash::{DefaultHasher, Hash, Hasher};
            let mut hasher = DefaultHasher::new();
            text.hash(&mut hasher);
            format!(".aligned-{:x}", hasher.finish())
        });
        let cache_file = cache_dir.join(format!("{clean_id}.{model_key}{reference_key}.v9.json"));

        if let Ok(bytes) = fs::read(&cache_file) {
            if let Ok(cached) = serde_json::from_slice::<Value>(&bytes) {
                if cached["whisperRevision"] == 9 && cached["syncedLyrics"].as_str().is_some_and(|s| !s.is_empty()) {
                    return Ok(cached);
                }
            }
        }

        if !is_transcription_stream_url(stream_url) {
            return Err("Недопустимый адрес аудиопотока".to_string());
        }

        let whisper_candidates = Self::find_whisper_candidates();
        if whisper_candidates.is_empty() {
            return Err("Движок Whisper не найден (положите whisper-cli.exe в папку whisper)".to_string());
        }
        let ffmpeg_exe = Self::find_ffmpeg().ok_or_else(|| "FFmpeg не найден для аудио-конвертации".to_string())?;

        let temp_dir = tempfile::Builder::new().prefix("onyx-whisper-").tempdir()
            .map_err(|e| format!("Не удалось создать временную папку Whisper: {}", e))?;
        let temp_wav = temp_dir.path().join("audio.wav");
        let temp_out_base = temp_dir.path().join("lyrics");
        let temp_lrc = temp_out_base.with_extension("lrc");
        let temp_json = temp_out_base.with_extension("json");

        // Decode to 16 kHz mono without stereo filtering that can suppress panned vocals.
        let mut ff_cmd = tokio::process::Command::new(&ffmpeg_exe);
        ff_cmd.kill_on_drop(true).args([
            "-nostdin", "-hide_banner", "-loglevel", "error", "-y",
            "-protocol_whitelist", "http,https,tcp,tls,crypto",
            "-headers", "Origin: https://soundcloud.com\r\nReferer: https://soundcloud.com/\r\n",
            "-i", stream_url,
        ]);
        if precise {
            ff_cmd.arg("-xerror");
        } else {
            ff_cmd.args(["-t", "420"]);
        }
        let audio_filter = if precise {
            "highpass=f=85,lowpass=f=7600,dynaudnorm=f=200:g=11:p=0.90"
        } else {
            "highpass=f=90,lowpass=f=7600,dynaudnorm=f=150:g=9:p=0.90"
        };
        ff_cmd.args([
            "-af", audio_filter,
            "-vn", "-ar", "16000", "-ac", "1", "-c:a", "pcm_s16le"
        ]).arg(&temp_wav);
        #[cfg(windows)]
        ff_cmd.creation_flags(0x08000000 | 0x00004000); // CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS

        let audio_timeout = if precise { 180 } else { 45 };
        let ff_status = tokio::time::timeout(std::time::Duration::from_secs(audio_timeout), ff_cmd.status()).await
            .map_err(|_| format!("Таймаут скачивания аудио для распознавания ({} сек)", audio_timeout))?
            .map_err(|e| format!("Ошибка запуска ffmpeg: {}", e))?;

        if !ff_status.success() || !temp_wav.exists() {
            return Err("Не удалось подготовить аудиофайл для Whisper".to_string());
        }

        // A speech detector can cut quiet vocals or sung syllables out of the mix.
        let model_path = if precise {
            self.ensure_whisper_model_named(PRECISE_WHISPER_MODEL).await?
        } else {
            self.ensure_whisper_model().await?
        };
        let audio_seconds = fs::metadata(&temp_wav).map_or(0.0, |file| file.len() as f64 / 32_000.0);

        let (lang_arg, prompt_arg) = Self::infer_whisper_language_and_prompt(title, artist, prompt);
        let threads_arg = std::thread::available_parallelism()
            .map(|n| n.get().clamp(1, 3))
            .unwrap_or(2)
            .to_string();

        let run_whisper_attempt = |exe: &Path, model: &Path, output_base: &Path, vad: Option<&Path>, use_dtw: bool, beam_size: Option<&str>| {
            #[cfg(target_os = "linux")]
            let mut cmd = if Path::new("/usr/bin/nice").is_file() {
                let mut background = tokio::process::Command::new("/usr/bin/nice");
                background.args(["-n", "10"]).arg(exe);
                background
            } else {
                tokio::process::Command::new(exe)
            };
            #[cfg(not(target_os = "linux"))]
            let mut cmd = tokio::process::Command::new(exe);
            cmd.kill_on_drop(true)
                .arg("-m").arg(model)
                .arg("-f").arg(&temp_wav)
                .args([
                    "-olrc", "-ojf",
                    "-l", lang_arg,
                    "-t", &threads_arg,
                    "-np",
                    "-sns",
                    "-sow",
                    "-mc", if precise { "128" } else { "64" },
                    "-et", "2.4",
                    "-lpt", "-1.0",
                    "--no-speech-thold", "0.75",
                ])
                .arg("-of").arg(output_base);
            if let Some(bs) = beam_size {
                cmd.args(["-bs", bs]);
            }
            if let Some(ref p) = prompt_arg {
                cmd.arg("--prompt").arg(p);
            }
            if let Some(vad_path) = vad {
                    cmd.arg("--vad")
                        .arg("-vm").arg(vad_path)
                        .args(["-vt", "0.35", "-vspd", "160", "-vsd", "500", "-vp", "220", "-vo", "0.10"]);
            }
            if use_dtw {
                if let Some(dtw) = Self::dtw_preset_for_model(model) {
                    cmd.args(["-nfa", "-dtw", dtw]);
                }
            }
            #[cfg(windows)]
            cmd.creation_flags(0x08000000 | 0x00004000); // CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS
            cmd
        };

        let whisper_timeout = if precise { 900 } else { 180 };
        let initial_beam = if precise { Some("3") } else { None };
        let mut succeeded = false;

        for exe in &whisper_candidates {
            let status = tokio::time::timeout(
                std::time::Duration::from_secs(whisper_timeout),
                run_whisper_attempt(exe, &model_path, &temp_out_base, None, true, initial_beam).status(),
            ).await;

            if matches!(status, Ok(Ok(exit)) if exit.success()) && (temp_json.exists() || temp_lrc.exists()) {
                succeeded = true;
                break;
            }
        }

        // Build cleaned words + natural phrase LRC from JSON (fixing missing DTW & -ml 48 orphan splits)
        let mut words = if succeeded { Self::extract_whisper_words(&temp_json) } else { Vec::new() };
        let mut built_lrc = if succeeded { Self::build_phrase_lrc_from_words(&words) } else { String::new() };

        // Fallback to raw .lrc if JSON produced nothing
        if succeeded && built_lrc.is_empty() {
            if let Ok(raw) = fs::read_to_string(&temp_lrc) {
                built_lrc = Self::clean_whisper_lrc(&raw);
            }
        }

        // Try speech filtering only when the full mix did not yield usable words.
        if !succeeded || Self::clustered_word_times(&words)
            || Self::whisper_output_is_low_quality(&built_lrc, audio_seconds)
        {
            if let Some(vad) = self.ensure_silero_vad_model().await {
                let retry = temp_dir.path().join("lyrics-vad");
                for exe in &whisper_candidates {
                    if !Self::whisper_supports_vad(exe).await { continue; }
                    let mut cmd = run_whisper_attempt(exe, &model_path, &retry, Some(&vad), false, Some("3"));
                    let status = tokio::time::timeout(std::time::Duration::from_secs(300), cmd.status()).await;
                    if !matches!(status, Ok(Ok(exit)) if exit.success()) { continue; }
                    let candidate = Self::extract_whisper_words(&retry.with_extension("json"));
                    let text = Self::build_phrase_lrc_from_words(&candidate);
                    if !Self::clustered_word_times(&candidate)
                        && !Self::whisper_output_is_low_quality(&text, audio_seconds)
                    {
                        words = candidate;
                        built_lrc = text;
                        succeeded = true;
                        break;
                    }
                }
            }
        }

        // If fast base/tiny model yielded too little and small isn't already active (and user didn't pass official lyrics),
        // only retry on small if small is ALREADY locally installed (avoid surprise 180+ MB download!).
        let low_quality = Self::whisper_output_is_low_quality(&built_lrc, audio_seconds);
        if low_quality && !precise && !model_path.to_string_lossy().contains("small") {
            let cfg_dir = self.config_path.parent();
            let local_small = Self::model_search_paths("ggml-small-q5_1.bin", cfg_dir)
                .into_iter()
                .chain(Self::model_search_paths("ggml-small.bin", cfg_dir))
                .find(|p| p.is_file());
            if let Some(small_model) = local_small {
                let small_base = temp_dir.path().join("lyrics-small");
                let small_json = small_base.with_extension("json");
                let small_lrc = small_base.with_extension("lrc");
                for exe in &whisper_candidates {
                    if let Ok(Ok(st)) = tokio::time::timeout(
                        std::time::Duration::from_secs(300),
                        run_whisper_attempt(exe, &small_model, &small_base, None, true, Some("3")).status(),
                    ).await {
                        if st.success() && (small_json.exists() || small_lrc.exists()) {
                            let candidate = Self::extract_whisper_words(&small_json);
                            let mut text = Self::build_phrase_lrc_from_words(&candidate);
                            if text.is_empty() {
                                if let Ok(raw) = fs::read_to_string(&small_lrc) {
                                    text = Self::clean_whisper_lrc(&raw);
                                }
                            }
                            if !Self::clustered_word_times(&candidate)
                                && !Self::whisper_output_is_low_quality(&text, audio_seconds)
                            {
                                words = candidate;
                                built_lrc = text;
                                succeeded = true;
                                break;
                            }
                        }
                    }
                }
            }
        }

        if !succeeded {
            return Err("Whisper не смог завершить распознавание".to_string());
        }
        if Self::whisper_output_is_low_quality(&built_lrc, audio_seconds) {
            return Err("Whisper распознал слишком мало разборчивого текста. Результат не сохранён.".to_string());
        }

        if Self::clustered_word_times(&words) {
            return Err("Whisper не смог определить время слов".to_string());
        }
        let aligned = reference.and_then(|text| Self::align_official_lyrics_to_words(text, &words));
        let lyrics_aligned = aligned.is_some();
        let mut result = Self::whisper_lyrics_result(aligned.unwrap_or(built_lrc), precise);
        result["lyricsAligned"] = Value::Bool(lyrics_aligned);

        if reference.is_none() || lyrics_aligned {
            if let Ok(mut staged) = tempfile::NamedTempFile::new_in(&cache_dir) {
                if serde_json::to_writer(&mut staged, &result).is_ok() {
                    let _ = staged.persist(&cache_file);
                }
            }
        }
        Ok(result)
    }

    fn whisper_timestamp(ticks: u64) -> String {
        format!("{:02}:{:02}.{:02}", ticks / 6000, ticks / 100 % 60, ticks % 100)
    }

    fn extract_whisper_words(json_path: &Path) -> Vec<(String, u64, u64, f64)> {
        let Ok(bytes) = fs::read(json_path) else { return Vec::new(); };
        let Ok(data) = serde_json::from_slice::<Value>(&bytes) else { return Vec::new(); };
        Self::extract_whisper_words_from_value(&data)
    }

    fn extract_whisper_words_from_value(data: &Value) -> Vec<(String, u64, u64, f64)> {
        #[derive(Clone)]
        struct RawWord {
            text: String,
            start_cs: Option<u64>,
            end_cs: Option<u64>,
            seg_from_cs: u64,
            seg_to_cs: u64,
            prob: f64,
        }

        let Some(segments) = data.get("transcription").and_then(Value::as_array) else {
            return Vec::new();
        };

        let mut raw_words: Vec<RawWord> = Vec::new();
        let mut prev_norm_line = String::new();
        let mut repeat_run = 0usize;

        for segment in segments {
            let Some(seg_text) = segment.get("text").and_then(Value::as_str) else { continue; };
            let trimmed = seg_text.trim();
            if !Self::whisper_has_lyric_words(trimmed) {
                continue;
            }
            let Some(offsets) = segment.get("offsets") else { continue; };
            let seg_from_cs = offsets.get("from").and_then(Value::as_u64).unwrap_or(0) / 10;
            let seg_to_cs = (offsets.get("to").and_then(Value::as_u64).unwrap_or(seg_from_cs * 10) / 10).max(seg_from_cs);

            let tokens = segment.get("tokens").and_then(Value::as_array);
            let mut seg_probs = Vec::new();
            let mut seg_words: Vec<RawWord> = Vec::new();

            if let Some(tokens) = tokens {
                // In whisper.cpp --vad mode, segment.offsets are mapped back to original audio time
                // while token.offsets and token.t_dtw stay in the concatenated VAD timeline.
                let tok_min_cs = tokens.iter()
                    .filter_map(|t| t.get("offsets").and_then(|o| o.get("from")).and_then(Value::as_u64).map(|ms| ms / 10))
                    .min()
                    .or_else(|| tokens.iter().filter_map(|t| t.get("t_dtw").and_then(Value::as_i64).filter(|&v| v >= 0).map(|v| v as u64)).min());
                let vad_shift: i64 = match tok_min_cs {
                    Some(tmin) if tmin + 35 < seg_from_cs || tmin > seg_to_cs + 35 => {
                        seg_from_cs as i64 - tmin as i64
                    }
                    _ => 0,
                };
                let shift_cs = |cs: u64| -> u64 { (cs as i64 + vad_shift).max(0) as u64 };

                for token in tokens {
                    let Some(tok_text) = token.get("text").and_then(Value::as_str) else { continue; };
                    if tok_text.starts_with("[_") && tok_text.ends_with(']') {
                        continue;
                    }
                    let prob = token.get("p").and_then(Value::as_f64).unwrap_or(0.5);
                    seg_probs.push(prob);

                    let tok_dtw = token.get("t_dtw").and_then(Value::as_i64)
                        .filter(|&t| t >= 0)
                        .map(|t| (t + vad_shift).max(0) as u64)
                        .filter(|&t| t >= seg_from_cs.saturating_sub(35) && t <= seg_to_cs + 35);
                    let tok_from = token.get("offsets")
                        .and_then(|o| o.get("from"))
                        .and_then(Value::as_u64)
                        .map(|ms| shift_cs(ms / 10));
                    let tok_to = token.get("offsets")
                        .and_then(|o| o.get("to"))
                        .and_then(Value::as_u64)
                        .map(|ms| shift_cs(ms / 10));

                    let start_cand = tok_dtw.or(tok_from).map(|t| t.clamp(seg_from_cs, seg_to_cs));
                    let end_cand = tok_to.map(|t| t.clamp(seg_from_cs, seg_to_cs));

                    let starts_new = tok_text.chars().next().is_some_and(char::is_whitespace) || seg_words.is_empty();
                    let piece = tok_text.trim();
                    if piece.is_empty() {
                        continue;
                    }
                    if starts_new {
                        seg_words.push(RawWord {
                            text: piece.to_string(),
                            start_cs: start_cand,
                            end_cs: end_cand,
                            seg_from_cs,
                            seg_to_cs,
                            prob,
                        });
                    } else if let Some(last) = seg_words.last_mut() {
                        last.text.push_str(piece);
                        if last.start_cs.is_none() {
                            last.start_cs = start_cand;
                        }
                        if end_cand.is_some() {
                            last.end_cs = end_cand;
                        }
                        last.prob = (last.prob + prob) * 0.5;
                    }
                }
            }

            if seg_words.is_empty() {
                for w in trimmed.split_whitespace() {
                    seg_words.push(RawWord {
                        text: w.to_string(),
                        start_cs: None,
                        end_cs: None,
                        seg_from_cs,
                        seg_to_cs,
                        prob: 0.5,
                    });
                }
            }

            let mean_prob = if seg_probs.is_empty() {
                0.5
            } else {
                seg_probs.iter().sum::<f64>() / seg_probs.len() as f64
            };
            let norm_line = Self::normalize_lyric_line_key(trimmed);
            if norm_line == prev_norm_line {
                repeat_run += 1;
            } else {
                prev_norm_line = norm_line;
                repeat_run = 1;
            }
            // Drop low-confidence hallucinated repetition loops without discarding the rest of the track
            if (mean_prob < 0.08 && repeat_run >= 2) || repeat_run >= 6 {
                continue;
            }

            // Fill missing timestamps inside the segment smoothly
            let count = seg_words.len();
            let span = seg_to_cs.saturating_sub(seg_from_cs);
            for (idx, w) in seg_words.iter_mut().enumerate() {
                if w.start_cs.is_none() {
                    let interp = seg_from_cs + (span * idx as u64) / (count.max(1) as u64);
                    w.start_cs = Some(interp);
                }
            }
            // Ensure monotonic non-decreasing starts inside segment
            for idx in 1..count {
                let prev = seg_words[idx - 1].start_cs.unwrap_or(seg_from_cs);
                if let Some(cur) = seg_words[idx].start_cs.as_mut() {
                    if *cur < prev {
                        *cur = prev;
                    }
                }
            }
            // Spread flat runs (multiple words collapsed onto one timestamp) proportionally across available span
            let mut run_start = 0usize;
            while run_start < count {
                let t0 = seg_words[run_start].start_cs.unwrap_or(seg_from_cs);
                let mut run_end = run_start + 1;
                while run_end < count && seg_words[run_end].start_cs.unwrap_or(t0) == t0 {
                    run_end += 1;
                }
                let run_len = run_end - run_start;
                if run_len >= 2 {
                    let next_t = if run_end < count {
                        seg_words[run_end].start_cs.unwrap_or(seg_to_cs)
                    } else {
                        seg_to_cs
                    };
                    let run_span = next_t.saturating_sub(t0);
                    if run_span >= (run_len as u64) * 8 {
                        let total_chars: usize = seg_words[run_start..run_end]
                            .iter()
                            .map(|w| w.text.chars().count().max(1))
                            .sum();
                        let mut acc_chars = 0usize;
                        for w in &mut seg_words[run_start..run_end] {
                            let s = t0 + (run_span * acc_chars as u64) / (total_chars.max(1) as u64);
                            w.start_cs = Some(s);
                            acc_chars += w.text.chars().count().max(1);
                        }
                    }
                }
                run_start = run_end;
            }
            for idx in 0..count {
                let s = seg_words[idx].start_cs.unwrap_or(seg_from_cs);
                let next_s = seg_words.get(idx + 1).and_then(|nw| nw.start_cs).unwrap_or(seg_to_cs);
                let e = seg_words[idx].end_cs.filter(|&ec| ec > s).unwrap_or(next_s).max(s).min(seg_to_cs.max(s));
                seg_words[idx].end_cs = Some(e);
            }

            raw_words.extend(seg_words);
        }

        let mut out: Vec<(String, u64, u64, f64)> = Vec::with_capacity(raw_words.len());
        let mut cursor = 0_u64;
        for w in raw_words {
            if !w.text.chars().any(char::is_alphanumeric) && !out.is_empty() {
                if let Some(last) = out.last_mut() {
                    let (ref mut prev_text, _, ref mut prev_end, _) = *last;
                    prev_text.push_str(&w.text);
                    *prev_end = (*prev_end).max(w.end_cs.unwrap_or(w.seg_to_cs));
                    continue;
                }
            }
            let start = w.start_cs.unwrap_or(w.seg_from_cs).max(cursor);
            let end = w.end_cs.unwrap_or(start).max(start);
            cursor = start;
            out.push((w.text, start, end, w.prob));
        }
        out
    }

    fn build_phrase_lrc_from_words(words: &[(String, u64, u64, f64)]) -> String {
        if words.is_empty() {
            return String::new();
        }
        fn strip_trailing_quotes(s: &str) -> &str {
            s.trim_end_matches(['"', '\'', '»', '”', ')', ']'])
        }
        let is_sentence_end = |s: &str| strip_trailing_quotes(s).ends_with(['.', '!', '?', '…']);
        let is_clause_end = |s: &str| strip_trailing_quotes(s).ends_with([',', ';', ':', '—', '–']);

        let mut lines: Vec<Vec<(String, u64, u64)>> = Vec::new();
        let mut current: Vec<(String, u64, u64)> = Vec::new();
        let mut current_chars = 0usize;

        for (idx, (text, start, end, _)) in words.iter().enumerate() {
            if !current.is_empty() {
                let (_, _, prev_end) = current[current.len() - 1];
                let prev_text = &current[current.len() - 1].0;
                let gap = start.saturating_sub(prev_end);
                let ends_sentence = is_sentence_end(prev_text);
                let ends_clause = is_clause_end(prev_text);
                let next_gap = words.get(idx + 1).map(|w| w.1.saturating_sub(*end)).unwrap_or(999);
                let finishes_phrase_soon = is_sentence_end(text) || next_gap >= 75;
                let projected_chars = current_chars + 1 + text.chars().count();

                // Prefer breaking on real sentence boundaries and longer musical pauses;
                // avoid wrapping right before the final 1-2 short words of a sentence.
                let should_break = gap >= 80
                    || (gap >= 55 && current_chars >= 18)
                    || (ends_sentence && (current_chars >= 8 || current.len() >= 2))
                    || (ends_clause && current_chars >= 28 && !finishes_phrase_soon)
                    || (projected_chars > 58
                        && current_chars >= 24
                        && !(finishes_phrase_soon && text.chars().count() <= 12 && projected_chars <= 72));

                if should_break {
                    lines.push(std::mem::take(&mut current));
                    current_chars = 0;
                }
            }
            current_chars += if current.is_empty() { 0 } else { 1 } + text.chars().count();
            current.push((text.clone(), *start, *end));
        }
        if !current.is_empty() {
            lines.push(current);
        }

        let mut out_lines = Vec::with_capacity(lines.len());
        for line in lines {
            let line_plain = line.iter().map(|(w, _, _)| w.as_str()).collect::<Vec<_>>().join(" ");
            if !Self::whisper_has_lyric_words(&line_plain) {
                continue;
            }
            let start_cs = line[0].1;
            let end_cs = line.last().map(|w| w.2).unwrap_or(start_cs);
            let mut formatted = format!("[{}]", Self::whisper_timestamp(start_cs));
            for (idx, (word, w_start, _)) in line.iter().enumerate() {
                if idx > 0 {
                    formatted.push(' ');
                }
                formatted.push_str(&format!("<{}>{}", Self::whisper_timestamp(*w_start), word));
            }
            if end_cs > line.last().map(|w| w.1).unwrap_or(0) {
                formatted.push_str(&format!("<{}>", Self::whisper_timestamp(end_cs)));
            }
            out_lines.push(formatted);
        }
        out_lines.join("\n")
    }

    fn word_similarity(a: &str, b: &str) -> f32 {
        if a.is_empty() || b.is_empty() {
            return 0.0;
        }
        if a == b {
            return 1.0;
        }
        let ac: Vec<char> = a.chars().collect();
        let bc: Vec<char> = b.chars().collect();
        if ac.len() <= 2 || bc.len() <= 2 {
            return if ac[0] == bc[0] && (ac.len() == 1 || bc.len() == 1 || ac.last() == bc.last()) { 0.55 } else { 0.0 };
        }
        let a_bigrams: Vec<(char, char)> = ac.windows(2).map(|w| (w[0], w[1])).collect();
        let mut b_bigrams: Vec<(char, char)> = bc.windows(2).map(|w| (w[0], w[1])).collect();
        let total = a_bigrams.len() + b_bigrams.len();
        let mut matches = 0usize;
        for bg in &a_bigrams {
            if let Some(pos) = b_bigrams.iter().position(|x| x == bg) {
                matches += 1;
                b_bigrams.swap_remove(pos);
            }
        }
        let dice = (2.0 * matches as f32) / (total as f32);
        let prefix_bonus = if ac[0] == bc[0] { 0.08 } else { 0.0 };
        (dice + prefix_bonus).min(0.95)
    }

    fn align_official_lyrics_to_words(plain_lyrics: &str, whisper_words: &[(String, u64, u64, f64)]) -> Option<String> {
        let official_lines: Vec<&str> = plain_lyrics.lines()
            .map(str::trim)
            .filter(|l| {
                if l.is_empty() { return false; }
                if l.starts_with('[') && l.ends_with(']') { return false; }
                if l.starts_with('(') && l.ends_with(')') && l.to_lowercase().contains("instrumental") { return false; }
                l.chars().any(char::is_alphanumeric)
            })
            .collect();
        if official_lines.is_empty() || whisper_words.is_empty() {
            return None;
        }

        let norm = |s: &str| -> String {
            s.to_lowercase()
                .chars()
                .filter(|c| c.is_alphanumeric())
                .map(|c| if c == 'ё' { 'е' } else { c })
                .collect()
        };

        struct OffWord {
            line_idx: usize,
            raw: String,
            norm: String,
        }
        let mut off_words = Vec::new();
        for (line_idx, line) in official_lines.iter().enumerate() {
            for token in line.split_whitespace() {
                let n = norm(token);
                if !n.is_empty() {
                    off_words.push(OffWord { line_idx, raw: token.to_string(), norm: n });
                }
            }
        }
        let wh_norm: Vec<String> = whisper_words.iter().map(|(w, _, _, _)| norm(w)).collect();
        let n = off_words.len();
        let m = wh_norm.len();
        if n == 0 || m == 0 || n > 2500 || m > 2500 {
            return None;
        }

        // Global DP alignment (Needleman-Wunsch) between official words and Whisper words
        let cols = m + 1;
        let mut dp = vec![0.0_f32; (n + 1) * cols];
        let mut trace = vec![0_u8; (n + 1) * cols]; // 1 = diag, 2 = up (skip off), 3 = left (skip wh)
        for i in 1..=n {
            dp[i * cols] = dp[(i - 1) * cols] - 0.35;
            trace[i * cols] = 2;
        }
        for j in 1..=m {
            dp[j] = dp[j - 1] - 0.25;
            trace[j] = 3;
        }

        for i in 1..=n {
            let ow = &off_words[i - 1].norm;
            let row = i * cols;
            let prev_row = (i - 1) * cols;
            for j in 1..=m {
                let sim = Self::word_similarity(ow, &wh_norm[j - 1]);
                let diag_score = dp[prev_row + j - 1] + if sim >= 0.50 { sim * 2.0 } else { -0.9 };
                let up_score = dp[prev_row + j] - 0.35;
                let left_score = dp[row + j - 1] - 0.25;

                if diag_score >= up_score && diag_score >= left_score {
                    dp[row + j] = diag_score;
                    trace[row + j] = 1;
                } else if up_score >= left_score {
                    dp[row + j] = up_score;
                    trace[row + j] = 2;
                } else {
                    dp[row + j] = left_score;
                    trace[row + j] = 3;
                }
            }
        }

        let mut matched: Vec<Option<(u64, u64)>> = vec![None; n];
        let mut anchor_count = 0usize;
        let mut i = n;
        let mut j = m;
        while i > 0 || j > 0 {
            match trace[i * cols + j] {
                1 if i > 0 && j > 0 => {
                    let sim = Self::word_similarity(&off_words[i - 1].norm, &wh_norm[j - 1]);
                    if sim >= 0.52 {
                        let (_, ws, we, _) = whisper_words[j - 1];
                        matched[i - 1] = Some((ws, we));
                        anchor_count += 1;
                    }
                    i -= 1;
                    j -= 1;
                }
                2 if i > 0 => { i -= 1; }
                _ if j > 0 => { j -= 1; }
                _ => break,
            }
        }

        let min_anchors = if n >= 20 { 6.max(n.div_ceil(3)) } else { 4.min(n).max(n.div_ceil(2)) };
        if anchor_count < min_anchors {
            return None;
        }

        // Interpolate missing word timestamps between anchor points proportionally to word length
        let first_anchor_idx = matched.iter().position(|x| x.is_some())?;
        let last_anchor_idx = matched.iter().rposition(|x| x.is_some())?;
        let mut word_times: Vec<(u64, u64)> = vec![(0, 0); n];

        let first_t = matched[first_anchor_idx].unwrap().0;
        for (k, time) in word_times.iter_mut().enumerate().take(first_anchor_idx) {
            let offset = ((first_anchor_idx - k) as u64) * 28;
            let s = first_t.saturating_sub(offset);
            *time = (s, s + 22);
        }

        let mut prev_anchor = first_anchor_idx;
        for idx in (first_anchor_idx + 1)..=last_anchor_idx {
            if let Some((cur_s, cur_e)) = matched[idx] {
                let (prev_s, prev_e) = matched[prev_anchor].unwrap();
                word_times[prev_anchor] = (prev_s, prev_e);
                let gap_count = idx - prev_anchor;
                if gap_count > 1 {
                    // Reserve space for skipped words even if the previous token ends at the next anchor.
                    let available = cur_s.saturating_sub(prev_s);
                    let step = (available / gap_count as u64).min(18);
                    let latest = cur_s.saturating_sub(step * (gap_count - 1) as u64);
                    let start_span = prev_e.max(prev_s + step).min(latest);
                    let end_span = cur_s;
                    let total_chars: usize = (prev_anchor + 1..idx).map(|k| off_words[k].raw.chars().count().max(1)).sum();
                    let mut acc = 0usize;
                    for k in (prev_anchor + 1)..idx {
                        let w_len = off_words[k].raw.chars().count().max(1);
                        let s = start_span + ((end_span - start_span) * acc as u64) / (total_chars.max(1) as u64);
                        acc += w_len;
                        let e = start_span + ((end_span - start_span) * acc as u64) / (total_chars.max(1) as u64);
                        word_times[k] = (s, e.max(s));
                    }
                }
                word_times[idx] = (cur_s, cur_e);
                prev_anchor = idx;
            }
        }
        word_times[last_anchor_idx] = matched[last_anchor_idx].unwrap();
        let last_end = word_times[last_anchor_idx].1;
        for (k, time) in word_times.iter_mut().enumerate().skip(last_anchor_idx + 1) {
            let step = ((k - last_anchor_idx) as u64) * 28;
            *time = (last_end + step, last_end + step + 22);
        }

        // Enforce strict monotonicity
        let mut cursor = 0_u64;
        for (s, e) in &mut word_times {
            *s = (*s).max(cursor);
            *e = (*e).max(*s);
            cursor = *s;
        }

        // Reassemble official lines with word-level <mm:ss.cc> tags
        let mut per_line: Vec<Vec<(String, u64, u64)>> = vec![Vec::new(); official_lines.len()];
        for (idx, ow) in off_words.into_iter().enumerate() {
            let (s, e) = word_times[idx];
            per_line[ow.line_idx].push((ow.raw, s, e));
        }

        let mut out_lines = Vec::new();
        for (line_idx, raw_line) in official_lines.iter().enumerate() {
            let line_words = &per_line[line_idx];
            if line_words.is_empty() {
                continue;
            }
            let start_cs = line_words[0].1;
            let end_cs = line_words.last().map(|w| w.2).unwrap_or(start_cs);
            let mut formatted = format!("[{}]", Self::whisper_timestamp(start_cs));
            // Keep punctuation-only tokens from raw_line if any, otherwise emit aligned words
            if line_words.len() == raw_line.split_whitespace().count() {
                for (idx, (token, ( _, ws, _ ))) in raw_line.split_whitespace().zip(line_words.iter()).enumerate() {
                    if idx > 0 { formatted.push(' '); }
                    formatted.push_str(&format!("<{}>{}", Self::whisper_timestamp(*ws), token));
                }
            } else {
                for (idx, (w, ws, _)) in line_words.iter().enumerate() {
                    if idx > 0 { formatted.push(' '); }
                    formatted.push_str(&format!("<{}>{}", Self::whisper_timestamp(*ws), w));
                }
            }
            if end_cs > line_words.last().map(|w| w.1).unwrap_or(0) {
                formatted.push_str(&format!("<{}>", Self::whisper_timestamp(end_cs)));
            }
            out_lines.push(formatted);
        }

        (!out_lines.is_empty()).then(|| out_lines.join("\n"))
    }

    fn whisper_lyrics_result(lrc: String, precise: bool) -> Value {
        let plain = lrc.lines()
            .map(|l| if let Some(idx) = l.find(']') { l[idx + 1..].trim() } else { l.trim() })
            .filter(|l| !l.is_empty() && !l.starts_with("[by:"))
            .map(|line| {
                let mut pieces = line.split('<');
                let mut text = pieces.next().unwrap_or_default().to_string();
                for piece in pieces {
                    if let Some((tag, rest)) = piece.split_once('>') {
                        if let Some((minutes, seconds)) = tag.split_once(':') {
                            if minutes.parse::<u64>().is_ok() && seconds.parse::<f64>().is_ok() {
                                text.push_str(rest);
                                continue;
                            }
                        }
                    }
                    text.push('<');
                    text.push_str(piece);
                }
                text
            })
            .collect::<Vec<_>>()
            .join("\n");

        serde_json::json!({
            "syncedLyrics": lrc,
            "plainLyrics": plain,
            "isAi": true,
            "whisperPrecise": precise,
            "whisperRevision": 9
        })
    }

    pub fn format_artist(u: &Value) -> FormattedArtist {
        let id = u.get("id").cloned().unwrap_or(Value::Null);
        let username = u.get("username").and_then(|v| v.as_str()).unwrap_or("Unknown").to_string();
        let permalink = u.get("permalink").and_then(|v| v.as_str()).unwrap_or("").to_string();
        
        let avatar = u.get("avatar_url").and_then(|v| v.as_str())
            .filter(|url| !url.contains("default_avatar")).unwrap_or("").to_string();

        let banner_url = u.get("visuals")
            .and_then(|v| v.get("visuals"))
            .and_then(|arr| arr.as_array())
            .and_then(|arr| arr.first())
            .and_then(|v| v.get("visual_url"))
            .and_then(|s| s.as_str())
            .map(|s| s.to_string());

        let followers_count = u.get("followers_count").and_then(|v| v.as_u64()).unwrap_or(0);
        let track_count = u.get("track_count").and_then(|v| v.as_u64()).unwrap_or(0);
        let description = u.get("description").and_then(|v| v.as_str()).map(|s| s.to_string());
        
        let verified = u.get("verified").and_then(|v| v.as_bool()).unwrap_or_else(|| {
            u.get("badges").and_then(|b| b.get("verified")).and_then(|v| v.as_bool()).unwrap_or(false)
        });

        let city = u.get("city").and_then(|v| v.as_str()).map(|s| s.to_string());
        let country = u.get("country_code").and_then(|v| v.as_str()).map(|s| s.to_string());
        let permalink_url = u.get("permalink_url").and_then(|v| v.as_str()).map(|s| s.to_string());

        FormattedArtist {
            id,
            username,
            permalink,
            avatar_url: avatar,
            banner_url,
            followers_count,
            track_count,
            description,
            verified,
            city,
            country,
            permalink_url,
        }
    }

    pub fn format_album(a: &Value) -> FormattedAlbum {
        let id = a.get("id").cloned().unwrap_or(Value::Null);
        let title = a.get("title").and_then(|v| v.as_str()).unwrap_or("Untitled Album").to_string();
        let artist = a.get("user").and_then(|u| u.get("username")).and_then(|v| v.as_str()).unwrap_or("Unknown Artist").to_string();
        let cover = ["artwork_url", "calculated_artwork_url"]
            .into_iter()
            .filter_map(|field| a.get(field).and_then(Value::as_str))
            .map(str::trim)
            .find(|url| tauri::Url::parse(url).is_ok_and(|url| {
                url.scheme() == "https" && url.host_str().is_some()
            }))
            .unwrap_or_default()
            .to_owned();
        let track_count = a.get("track_count").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let release_year = a.get("release_date")
            .or_else(|| a.get("created_at"))
            .and_then(|v| v.as_str())
            .and_then(|s| s.get(0..4))
            .map(|s| s.to_string());
        let permalink_url = a.get("permalink_url").and_then(|v| v.as_str()).map(|s| s.to_string());

        FormattedAlbum {
            id,
            title,
            artist,
            cover,
            track_count,
            release_year,
            permalink_url,
        }
    }

    pub async fn search_artists(&self, query: &str, limit: Option<usize>) -> Result<Vec<FormattedArtist>, String> {
        let clean = query.trim();
        if clean.is_empty() {
            return Ok(Vec::new());
        }
        let client_id = self.get_client_id().await;
        let lim = limit.unwrap_or(5);
        let url = format!(
            "https://api-v2.soundcloud.com/search/users?q={}&limit={}&client_id={}",
            urlencoding_simple(clean),
            lim,
            client_id
        );
        let cfg = self.load_config();
        let mut req = self.http.get(&url);
        if let Some(auth) = self.auth_header(&cfg) {
            req = req.header("Authorization", auth);
        }
        let res = req.send().await.map_err(|e| e.to_string())?;
        if res.status().is_success() {
            let data: Value = res.json().await.map_err(|e| e.to_string())?;
            let mut artists = Vec::new();
            if let Some(arr) = data.get("collection").and_then(|v| v.as_array()) {
                for u in arr {
                    artists.push(Self::format_artist(u));
                }
            }
            Ok(artists)
        } else {
            Err(format!("Search artists failed: status {}", res.status()))
        }
    }

    pub async fn get_artist(&self, query: &str) -> Result<FormattedArtist, String> {
        let clean = query.trim();
        if clean.is_empty() {
            return Err("Artist query cannot be empty".to_string());
        }
        let client_id = self.get_client_id().await;
        let cfg = self.load_config();

        let is_numeric = clean.chars().all(|c| c.is_ascii_digit());
        let url = if is_numeric {
            format!("https://api-v2.soundcloud.com/users/{}?client_id={}", clean, client_id)
        } else {
            format!(
                "https://api-v2.soundcloud.com/search/users?q={}&limit=5&client_id={}",
                urlencoding_simple(clean),
                client_id
            )
        };

        let mut req = self.http.get(&url);
        if let Some(auth) = self.auth_header(&cfg) {
            req = req.header("Authorization", auth);
        }
        let res = req.send().await.map_err(|e| e.to_string())?;
        if res.status().is_success() {
            let data: Value = res.json().await.map_err(|e| e.to_string())?;
            if is_numeric {
                Ok(Self::format_artist(&data))
            } else {
                let collection = data.get("collection").and_then(|v| v.as_array());
                if let Some(arr) = collection {
                    if !arr.is_empty() {
                        let clean_lower = clean.to_lowercase();
                        // 1. Exact verified match (e.g. "The Smiths", "Alex G", "MF Doom")
                        let best = arr.iter().find(|u| {
                            let un = u.get("username").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
                            let pl = u.get("permalink").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
                            let ver = u.get("verified").and_then(|v| v.as_bool()).unwrap_or(false);
                            ver && (un == clean_lower || pl == clean_lower)
                        })
                        // 2. Exact username / permalink match
                        .or_else(|| arr.iter().find(|u| {
                            let un = u.get("username").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
                            let pl = u.get("permalink").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
                            un == clean_lower || pl == clean_lower
                        }))
                        // 3. Any verified artist
                        .or_else(|| arr.iter().find(|u| {
                            u.get("verified").and_then(|v| v.as_bool()).unwrap_or(false)
                        }))
                        // 4. Fall back to user with the highest follower count
                        .or_else(|| arr.iter().max_by_key(|u| {
                            u.get("followers_count").and_then(|v| v.as_u64()).unwrap_or(0)
                        }))
                        .unwrap_or(&arr[0]);

                        return Ok(Self::format_artist(best));
                    }
                }
                Err(format!("Artist '{}' not found", clean))
            }
        } else {
            Err(format!("Get artist failed: status {}", res.status()))
        }
    }

    pub async fn get_artist_tracks(&self, user_id: Value, limit: Option<usize>) -> Result<Vec<FormattedTrack>, String> {
        let id_str = if let Some(n) = user_id.as_i64() {
            n.to_string()
        } else if let Some(s) = user_id.as_str() {
            s.trim_matches('"').to_string()
        } else {
            user_id.to_string().trim_matches('"').to_string()
        };
        if id_str.is_empty() || !id_str.chars().all(|c| c.is_ascii_digit()) {
            return Ok(Vec::new());
        }
        let lim = limit.unwrap_or(50);

        // 1. Try /toptracks first so "Популярные треки" actually shows the artist's real top hits
        let toptracks_url = format!("https://api-v2.soundcloud.com/users/{}/toptracks?limit={}", id_str, lim);
        if let Ok(data) = self.public_v2_get_json(&toptracks_url).await {
            if let Some(arr) = data.get("collection").and_then(|v| v.as_array()) {
                let tracks: Vec<FormattedTrack> = arr.iter().map(|t| Self::format_track(t, false)).collect();
                if !tracks.is_empty() {
                    return Ok(tracks);
                }
            }
        }

        // 2. Fall back to /tracks if /toptracks is empty or unsupported
        let url = format!("https://api-v2.soundcloud.com/users/{}/tracks?limit={}", id_str, lim);
        let data = self.public_v2_get_json(&url)
            .await
            .map_err(|e| format!("Get artist tracks failed: {}", e))?;
        let mut tracks = Vec::new();
        if let Some(arr) = data.get("collection").and_then(|v| v.as_array()) {
            for t in arr {
                tracks.push(Self::format_track(t, false));
            }
        }
        Ok(tracks)
    }

    pub async fn get_artist_albums(&self, user_id: Value, limit: Option<usize>) -> Result<Vec<FormattedAlbum>, String> {
        let client_id = self.get_client_id().await;
        let cfg = self.load_config();
        let id_str = if let Some(n) = user_id.as_i64() {
            n.to_string()
        } else if let Some(s) = user_id.as_str() {
            s.trim_matches('"').to_string()
        } else {
            user_id.to_string().trim_matches('"').to_string()
        };
        if id_str.is_empty() || !id_str.chars().all(|c| c.is_ascii_digit()) {
            return Ok(Vec::new());
        }
        let lim = limit.unwrap_or(20);
        let url = format!(
            "https://api-v2.soundcloud.com/users/{}/albums?limit={}&client_id={}",
            id_str,
            lim,
            client_id
        );
        let mut req = self.http.get(&url);
        if let Some(auth) = self.auth_header(&cfg) {
            req = req.header("Authorization", auth);
        }
        let res = req.send().await.map_err(|e| e.to_string())?;
        let mut albums = Vec::new();
        if res.status().is_success() {
            let data: Value = res.json().await.map_err(|e| e.to_string())?;
            if let Some(arr) = data.get("collection").and_then(|v| v.as_array()) {
                for a in arr {
                    albums.push(Self::format_album(a));
                }
            }
        }
        if albums.is_empty() {
            let pl_url = format!(
                "https://api-v2.soundcloud.com/users/{}/playlists_without_albums?limit={}&client_id={}",
                id_str,
                lim,
                client_id
            );
            let mut pl_req = self.http.get(&pl_url);
            if let Some(auth) = self.auth_header(&cfg) {
                pl_req = pl_req.header("Authorization", auth);
            }
            if let Ok(pl_res) = pl_req.send().await {
                if pl_res.status().is_success() {
                    if let Ok(pl_data) = pl_res.json::<Value>().await {
                        if let Some(arr) = pl_data.get("collection").and_then(|v| v.as_array()) {
                            for a in arr {
                                albums.push(Self::format_album(a));
                            }
                        }
                    }
                }
            }
        }
        Ok(albums)
    }








    pub async fn get_liked_tracks(&self, limit: usize) -> Result<Vec<FormattedTrack>, String> {
        let _refresh_guard = self.likes_refresh.lock().await;
        let (cfg, revision_at_start) = {
            let _requests = self.like_requests.lock().await;
            let revision = self.likes_revision.lock().unwrap_or_else(|e| e.into_inner());
            (self.load_config(), *revision)
        };
        let client_id = self.get_client_id().await;
        let mut token_opt = self.auth_header(&cfg);

        // 1. Determine or auto-resolve numeric user ID
        let mut active_user_id = if let Some(ref uid) = cfg.user_id {
            if let Some(n) = uid.as_i64() {
                n.to_string()
            } else if let Some(s) = uid.as_str() {
                s.to_string()
            } else {
                uid.to_string().trim_matches(&['"', '\''][..]).to_string()
            }
        } else if let Some(ref prof) = cfg.user_profile {
            prof.get("id")
                .and_then(|v| v.as_i64().map(|n| n.to_string()).or_else(|| v.as_str().map(|s| s.to_string())))
                .unwrap_or_default()
        } else if let Some(ref raw_tok) = cfg.oauth_token {
            Self::extract_user_id_from_token(raw_tok).unwrap_or_default()
        } else {
            String::new()
        };

        if (active_user_id.is_empty() || active_user_id == "me" || active_user_id == "1000000") && token_opt.is_some() {
            if let Ok((uid_num, _)) = self.ensure_active_user().await {
                active_user_id = uid_num.to_string();
            }
        }

        // 2. Build candidate start endpoints in order of priority:
        let mut candidate_endpoints = Vec::new();
        if !active_user_id.is_empty() && active_user_id != "me" {
            candidate_endpoints.push(format!(
                "https://api-v2.soundcloud.com/users/{}/track_likes?client_id={}&limit=50&linked_partitioning=1",
                active_user_id, client_id
            ));
            candidate_endpoints.push(format!(
                "https://api-v2.soundcloud.com/users/{}/likes?client_id={}&limit=50&linked_partitioning=1",
                active_user_id, client_id
            ));
        }
        if token_opt.is_some() {
            candidate_endpoints.push(format!(
                "https://api-v2.soundcloud.com/me/track_likes?client_id={}&limit=50&linked_partitioning=1",
                client_id
            ));
        }

        let mut all_tracks: Vec<FormattedTrack> = Vec::new();
        if self.is_like_rate_limited() {
            return Err("SoundCloud временно ограничил лайки (429)".into());
        }
        let mut seen_ids = HashSet::new();
        let mut fetched = false;
        let mut complete = false;

        'endpoints: for start_url in candidate_endpoints {
            all_tracks.clear();
            let mut next_url = Some(start_url);
            seen_ids.clear();
            let mut visited = HashSet::new();

            while let Some(url) = next_url {
                if limit > 0 && all_tracks.len() >= limit { break; }
                if !visited.insert(url.clone()) { break; }
                if visited.len() > 1 {
                    tokio::time::sleep(std::time::Duration::from_millis(150)).await;
                }

                let mut req = self.http.get(&url)
                    .header("User-Agent", USER_AGENT)
                    .header("Accept", "application/json")
                    .header("Origin", "https://soundcloud.com")
                    .header("Referer", "https://soundcloud.com/");

                if let Some(ref tok) = token_opt {
                    req = req.header("Authorization", tok);
                }

                let mut res = match req.send().await {
                    Ok(r) => r,
                    Err(_) => continue 'endpoints,
                };

                if res.status() == reqwest::StatusCode::UNAUTHORIZED && token_opt.is_some() {
                    // Token rejected with 401: drop token and retry public endpoint without Authorization
                    token_opt = None;
                    if !url.contains("/me/") && !url.contains("/me?") {
                        let retry_req = self.http.get(&url)
                            .header("User-Agent", USER_AGENT)
                            .header("Accept", "application/json")
                            .header("Origin", "https://soundcloud.com")
                            .header("Referer", "https://soundcloud.com/");
                        if let Ok(r) = retry_req.send().await {
                            res = r;
                        }
                    }
                }

                if res.status().as_u16() == 429 {
                    self.set_like_rate_limited(std::time::Duration::from_secs(1800));
                    return Err("SoundCloud временно ограничил лайки (429)".into());
                }
                if !res.status().is_success() {
                    continue 'endpoints;
                }

                let body: Value = match res.json().await {
                    Ok(j) => j,
                    Err(_) => continue 'endpoints,
                };

                let collection = body.get("collection").and_then(|v| v.as_array());
                if let Some(items) = collection {
                    for item in items {
                        let track_obj = if item.get("track").is_some() {
                            item.get("track").unwrap()
                        } else {
                            item
                        };

                        if track_obj.get("id").is_some() && track_obj.get("title").is_some() {
                            let tid = track_obj.get("id").cloned().unwrap_or(Value::Null);
                            if !tid.is_null() && seen_ids.insert(LikesCache::track_id(&tid)) {
                                all_tracks.push(Self::format_track(track_obj, true));
                            }
                        }
                    }
                } else {
                    continue 'endpoints;
                }

                if !matches!(body.get("next_href"), Some(Value::Null | Value::String(_))) { break; }
                let next = body.get("next_href").and_then(Value::as_str);
                if next.is_some_and(|url| !is_soundcloud_api_url(url)) { break; }
                next_url = next.map(|s| {
                    if !s.contains("client_id=") {
                        let sep = if s.contains('?') { "&" } else { "?" };
                        format!("{}{}client_id={}", s, sep, client_id)
                    } else {
                        s.to_string()
                    }
                });
                if next_url.is_none() {
                    complete = true;
                    break;
                }
            }

            fetched = true;
            break;
        }

        if !fetched || (limit == 0 && !complete) {
            return Err("Не удалось загрузить все лайки. Локальная библиотека сохранена".into());
        }
        let current_cfg = {
            let revision = self.likes_revision.lock().unwrap_or_else(|e| e.into_inner());
            let current = self.load_config();
            let account = Self::likes_account(&current);
            if account.is_empty() || active_user_id != account || current.oauth_token != cfg.oauth_token {
                return Err("Сессия SoundCloud изменилась".into());
            }
            let mut cache = self.load_likes_cache(&current)?;
            cache.update_remote(all_tracks, &account, complete && token_opt.is_some(), *revision == revision_at_start);
            self.save_likes_cache(&cache)?;
            current
        };
        if limit == 0 {
            if token_opt.is_none() && cfg.oauth_token.as_deref().is_some_and(|t| !t.is_empty()) {
                return Err("Для отправки изменений войдите в SoundCloud заново".into());
            }
            self.retry_like_changes(&current_cfg).await?;
            let latest = self.load_config();
            if latest.oauth_token != current_cfg.oauth_token || Self::likes_account(&latest) != active_user_id {
                return Err("Сессия SoundCloud изменилась".into());
            }
        }
        Ok(self.load_local_likes())
    }

    pub fn find_yt_dlp() -> std::path::PathBuf {
        #[cfg(windows)]
        {
            if let Ok(exe) = std::env::current_exe() {
                if let Some(dir) = exe.parent() {
                    let cand = dir.join("yt-dlp.exe");
                    if cand.exists() {
                        return cand;
                    }
                }
            }
            let cand_f = std::path::PathBuf::from(r"f:\Soundcloud\yt-dlp.exe");
            if cand_f.exists() {
                return cand_f;
            }
            let cand_wg = std::path::PathBuf::from(r"C:\Users\games\AppData\Local\Microsoft\WinGet\Packages\yt-dlp.yt-dlp_Microsoft.Winget.Source_8wekyb3d8bbwe\yt-dlp.exe");
            if cand_wg.exists() {
                return cand_wg;
            }
        }
        #[cfg(not(windows))]
        {
            if let Ok(exe) = std::env::current_exe() {
                if let Some(dir) = exe.parent() {
                    let cand = dir.join("yt-dlp");
                    if cand.is_file() {
                        return cand;
                    }
                }
            }
            if let Ok(home) = std::env::var("HOME") {
                let cand = PathBuf::from(home).join(".local").join("bin").join("yt-dlp");
                if cand.is_file() {
                    return cand;
                }
            }
            if let Some(path_var) = std::env::var_os("PATH") {
                for dir in std::env::split_paths(&path_var) {
                    let cand = dir.join("yt-dlp");
                    if cand.is_file() {
                        return cand;
                    }
                }
            }
            for dir in &["/usr/local/bin", "/usr/bin"] {
                let cand = Path::new(dir).join("yt-dlp");
                if cand.is_file() {
                    return cand;
                }
            }
        }
        std::path::PathBuf::from("yt-dlp")
    }







    fn yt_http_client() -> &'static reqwest::Client {
        YT_HTTP_CLIENT.get_or_init(|| {
            reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(10))
                .build()
                .unwrap_or_else(|_| reqwest::Client::new())
        })
    }

    fn parse_clock_duration_sec(text: &str) -> f64 {
        let parts: Vec<f64> = text
            .trim()
            .split(':')
            .filter_map(|p| p.trim().parse::<f64>().ok())
            .collect();
        match parts.as_slice() {
            [m, s] => m * 60.0 + s,
            [h, m, s] => h * 3600.0 + m * 60.0 + s,
            _ => 0.0,
        }
    }

    async fn fetch_yt_visitor_data(http: &reqwest::Client, video_id: &str, force_refresh: bool) -> Option<String> {
        let cache = YT_VISITOR_CACHE
            .get_or_init(|| std::sync::Mutex::new((String::new(), std::time::Instant::now() - std::time::Duration::from_secs(3600))));
        if !force_refresh {
            if let Ok(guard) = cache.lock() {
                if !guard.0.is_empty() && guard.1.elapsed() < std::time::Duration::from_secs(1800) {
                    return Some(guard.0.clone());
                }
            }
        }
        let watch_url = format!("https://www.youtube.com/watch?v={}", video_id);
        let res = http
            .get(&watch_url)
            .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36")
            .header("Accept-Language", "en-US,en;q=0.9")
            .send()
            .await
            .ok()?;
        if !res.status().is_success() {
            return None;
        }
        let html = res.text().await.ok()?;
        let marker = "\"visitorData\":\"";
        let start = html.find(marker)? + marker.len();
        let rest = &html[start..];
        let end = rest.find('"')?;
        let vd = rest[..end].trim().to_string();
        if vd.is_empty() {
            return None;
        }
        if let Ok(mut guard) = cache.lock() {
            *guard = (vd.clone(), std::time::Instant::now());
        }
        Some(vd)
    }

    fn pick_innertube_audio_url(streaming: Option<&Value>, allow_progressive_mp4: bool) -> Option<String> {
        let mut best: Option<(i32, u64, String)> = None;
        for arr_key in ["adaptiveFormats", "formats"] {
            let Some(arr) = streaming.and_then(|s| s.get(arr_key)).and_then(|v| v.as_array()) else {
                continue;
            };
            for fmt in arr {
                let Some(url) = fmt.get("url").and_then(|v| v.as_str()).filter(|u| u.starts_with("http")) else {
                    continue;
                };
                let mime = fmt.get("mimeType").and_then(|v| v.as_str()).unwrap_or("");
                let is_audio = mime.starts_with("audio/");
                let is_prog_mp4 = allow_progressive_mp4 && arr_key == "formats" && mime.starts_with("video/mp4");
                if !is_audio && !is_prog_mp4 {
                    continue;
                }
                let rank = if mime.contains("audio/mp4") {
                    0
                } else if is_audio {
                    1
                } else {
                    2
                };
                let bitrate = fmt.get("bitrate").and_then(|v| v.as_u64()).unwrap_or(0);
                let better = match &best {
                    None => true,
                    Some((best_rank, best_br, _)) => {
                        (rank, std::cmp::Reverse(bitrate)) < (*best_rank, std::cmp::Reverse(*best_br))
                    }
                };
                if better {
                    best = Some((rank, bitrate, url.to_string()));
                }
            }
        }
        best.map(|(_, _, url)| url)
    }

    async fn request_innertube_player(
        http: &reqwest::Client,
        video_id: &str,
        cname: &str,
        cver: &str,
        ua: &str,
        extra: &Value,
        visitor_data: Option<&str>,
    ) -> Option<Value> {
        let mut client_obj = serde_json::json!({
            "clientName": cname,
            "clientVersion": cver,
            "hl": "en",
            "gl": "US"
        });
        if let (Some(dst), Some(src)) = (client_obj.as_object_mut(), extra.as_object()) {
            for (k, v) in src {
                dst.insert(k.clone(), v.clone());
            }
        }
        let payload = serde_json::json!({
            "videoId": video_id,
            "context": { "client": client_obj },
            "contentCheckOk": true,
            "racyCheckOk": true
        });
        let mut req = http
            .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
            .header("Content-Type", "application/json")
            .header("User-Agent", ua)
            .json(&payload);
        if let Some(vd) = visitor_data {
            req = req.header("X-Goog-Visitor-Id", vd);
        }
        let res = req.send().await.ok()?;
        if !res.status().is_success() {
            return None;
        }
        res.json::<Value>().await.ok()
    }

    async fn fetch_innertube_audio_url(http: &reqwest::Client, video_id: &str) -> Option<String> {
        // VISIONOS returns PoToken-free audio/mp4 (itag 140) that accepts non-Range & full-length playback.
        const VISIONOS_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";
        let visionos_extra = serde_json::json!({
            "deviceMake": "Apple",
            "deviceModel": "RealityDevice17,1",
            "osName": "visionOS",
            "osVersion": "26.5.23O471",
            "userAgent": VISIONOS_UA
        });
        if let Some(data) = Self::request_innertube_player(
            http, video_id, "VISIONOS", "1.02", VISIONOS_UA, &visionos_extra, None
        ).await {
            if let Some(url) = Self::playable_youtube_url(
                Self::pick_innertube_audio_url(data.get("streamingData"), false),
            ).await {
                return Some(url);
            }
        }

        let clients = [
            (
                "ANDROID",
                "20.10.38",
                "com.google.android.youtube/20.10.38 (Linux; U; Android 14) gzip",
                serde_json::json!({ "androidSdkVersion": 34, "osName": "Android", "osVersion": "14" }),
            ),
            (
                "IOS",
                "20.10.4",
                "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)",
                serde_json::json!({ "deviceMake": "Apple", "deviceModel": "iPhone16,2", "osName": "iOS", "osVersion": "18.3.2.22D82" }),
            ),
        ];

        for refresh in [false, true] {
            let visitor_data = Self::fetch_yt_visitor_data(http, video_id, refresh).await;
            for (cname, cver, ua, extra) in &clients {
                let Some(data) = Self::request_innertube_player(
                    http, video_id, cname, cver, ua, extra, visitor_data.as_deref()
                ).await else {
                    continue;
                };
                // On ANDROID/IOS fallback, prefer progressive MP4 (formats) first if available, since adaptiveFormats may 403 past 1MB.
                let streaming = data.get("streamingData");
                let progressive = Self::pick_innertube_audio_url(
                    streaming.and_then(|s| s.get("formats")).map(|f| serde_json::json!({ "formats": f })).as_ref(), true,
                );
                let other = Self::pick_innertube_audio_url(streaming, true)
                    .filter(|url| Some(url) != progressive.as_ref());
                if let Some(url) = Self::playable_youtube_url(progressive).await {
                    return Some(url);
                }
                if let Some(url) = Self::playable_youtube_url(other).await {
                    return Some(url);
                }
            }
            if refresh {
                break;
            }
        }
        None
    }

    async fn search_youtube_web(http: &reqwest::Client, query: &str) -> Vec<(String, String, String, f64)> {
        let payload = serde_json::json!({
            "context": {
                "client": {
                    "clientName": "WEB",
                    "clientVersion": "2.20250101.00.00",
                    "hl": "en",
                    "gl": "US"
                }
            },
            "query": query,
            "params": "EgIQAQ%3D%3D"
        });
        let Ok(res) = http
            .post("https://www.youtube.com/youtubei/v1/search?prettyPrint=false")
            .header("Content-Type", "application/json")
            .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36")
            .json(&payload)
            .send()
            .await
        else {
            return Vec::new();
        };
        let Ok(data) = res.json::<Value>().await else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let sections = data
            .get("contents")
            .and_then(|c| c.get("twoColumnSearchResultsRenderer"))
            .and_then(|r| r.get("primaryContents"))
            .and_then(|p| p.get("sectionListRenderer"))
            .and_then(|s| s.get("contents"))
            .and_then(|a| a.as_array())
            .cloned()
            .unwrap_or_default();
        for sec in sections {
            let Some(items) = sec
                .get("itemSectionRenderer")
                .and_then(|r| r.get("contents"))
                .and_then(|a| a.as_array())
            else {
                continue;
            };
            for item in items.iter().take(12) {
                let Some(vr) = item.get("videoRenderer") else {
                    continue;
                };
                let Some(vid) = vr.get("videoId").and_then(|v| v.as_str()).filter(|s| s.len() == 11) else {
                    continue;
                };
                let title = vr
                    .get("title")
                    .and_then(|t| t.get("runs"))
                    .and_then(|r| r.as_array())
                    .map(|runs| runs.iter().filter_map(|r| r.get("text").and_then(|v| v.as_str())).collect::<String>())
                    .unwrap_or_default();
                let owner = vr
                    .get("ownerText")
                    .and_then(|t| t.get("runs"))
                    .and_then(|r| r.as_array())
                    .map(|runs| runs.iter().filter_map(|r| r.get("text").and_then(|v| v.as_str())).collect::<String>())
                    .unwrap_or_default();
                let dur_sec = vr
                    .get("lengthText")
                    .and_then(|l| l.get("simpleText"))
                    .and_then(|v| v.as_str())
                    .map(Self::parse_clock_duration_sec)
                    .unwrap_or(0.0);
                if !title.is_empty() {
                    out.push((vid.to_string(), title, owner, dur_sec));
                }
            }
        }
        out
    }

    fn score_youtube_candidate(
        lower_orig_artist: &str,
        lower_orig_title: &str,
        target_sec: f64,
        v_title: &str,
        uploader: &str,
        dur_sec: f64,
    ) -> Option<i32> {
        const UNWANTED: [&str; 15] = [
            "live", "cover", "remix", "reaction", "tutorial", "karaoke",
            "instrumental", "hour", "slowed", "reverb", "sped up", "speed up",
            "nightcore", "8d", "loop",
        ];
        let lower_v_title = v_title.to_lowercase();
        let lower_uploader = uploader.to_lowercase();
        let diff = if target_sec > 0.0 && dur_sec > 0.0 {
            (dur_sec - target_sec).abs()
        } else {
            0.0
        };
        if target_sec > 0.0 && dur_sec > 0.0 && diff > 8.0 {
            return None;
        }
        if UNWANTED
            .iter()
            .any(|kw| lower_v_title.contains(kw) && !lower_orig_title.contains(kw))
        {
            return None;
        }

        let clean_vt = lower_v_title
            .replace(&format!("{} - ", lower_orig_artist), "")
            .replace(&format!("{} – ", lower_orig_artist), "")
            .replace(&format!("{}: ", lower_orig_artist), "")
            .trim()
            .to_string();

        let title_tokens: Vec<&str> = lower_orig_title
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.chars().count() >= 2)
            .collect();
        let title_matched = clean_vt == lower_orig_title
            || lower_v_title.contains(lower_orig_title)
            || (!title_tokens.is_empty() && title_tokens.iter().any(|w| lower_v_title.contains(w)));
        if !lower_orig_title.is_empty() && !title_matched {
            return None;
        }

        let mut score: i32 = 0;
        if !lower_orig_artist.is_empty()
            && (lower_uploader == lower_orig_artist || lower_uploader.contains(lower_orig_artist))
        {
            score += 100;
        } else if lower_uploader.ends_with("- topic") || lower_uploader.contains("topic") {
            score += 60;
        }

        if clean_vt == lower_orig_title {
            score += 70;
        } else if lower_v_title.contains(lower_orig_title) {
            score += 35;
        }
        if target_sec > 0.0 && dur_sec > 0.0 {
            if diff <= 2.0 {
                score += 30;
            } else if diff <= 5.0 {
                score += 15;
            }
        }
        Some(score)
    }

    pub fn invalidate_youtube_stream_url(url: &str) {
        if let Some(cache) = YT_STREAM_URL_CACHE.get() {
            if let Ok(mut c) = cache.lock() {
                c.retain(|_, (cached_url, _)| cached_url != url);
            }
        }
    }

    async fn playable_youtube_url(candidate: Option<String>) -> Option<String> {
        let url = candidate?;
        crate::auth_server::is_youtube_stream_playable(&url).await.then_some(url)
    }

    async fn run_ytdlp(
        mut command: tokio::process::Command,
        args: &[&str],
        timeout: std::time::Duration,
    ) -> Option<std::process::Output> {
        command.kill_on_drop(true).args(args);
        #[cfg(windows)]
        command.creation_flags(0x08000000);

        let output = tokio::time::timeout(timeout, command.output()).await.ok()?.ok()?;
        output.status.success().then_some(output)
    }

    async fn fetch_ytdlp_audio_url(command: tokio::process::Command, yt_url: &str) -> Option<String> {
        let args = [
            "--no-warnings",
            "--no-playlist",
            "-g",
            "-f",
            "bestaudio[ext=m4a]/140/bestaudio",
            yt_url,
        ];
        let output = Self::run_ytdlp(command, &args, std::time::Duration::from_secs(14)).await?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let candidate = stdout.lines().map(str::trim).find(|line| line.starts_with("https://"));
        Self::playable_youtube_url(candidate.map(str::to_owned)).await
    }

    async fn resolve_ytdlp_stream(video_id: &str) -> Option<String> {
        let yt_url = format!("https://www.youtube.com/watch?v={video_id}");
        let command = tokio::process::Command::new(Self::find_yt_dlp());
        if let Some(url) = Self::fetch_ytdlp_audio_url(command, &yt_url).await {
            return Some(url);
        }
        #[cfg(not(windows))]
        {
            // Extraction can fail transiently for the same video. Keep both attempts
            // within a single deadline while the HTTP resolver runs independently.
            tokio::time::timeout(std::time::Duration::from_secs(10), async {
                for _ in 0..2 {
                    let mut command = tokio::process::Command::new("uvx");
                    command.args(["--offline", "yt-dlp"]);
                    if let Some(url) = Self::fetch_ytdlp_audio_url(command, &yt_url).await {
                        return Some(url);
                    }
                }
                None
            }).await.ok().flatten()
        }
        #[cfg(windows)]
        None
    }

    async fn search_youtube_with_yt_dlp(search_text: &str) -> Vec<(String, String, String, f64)> {
        let query = format!("ytsearch8:{search_text}");
        let args = [
            "--no-warnings",
            "--no-playlist",
            "--flat-playlist",
            "--print",
            "%(id)s\t%(duration)s\t%(title)s\t%(uploader)s",
            &query,
        ];
        let timeout = std::time::Duration::from_secs(10);
        let output = Self::run_ytdlp(tokio::process::Command::new(Self::find_yt_dlp()), &args, timeout).await;
        #[cfg(not(windows))]
        let output = if output.is_none() {
            let mut command = tokio::process::Command::new("uvx");
            command.args(["--offline", "yt-dlp"]);
            Self::run_ytdlp(command, &args, timeout).await
        } else {
            output
        };
        let Some(output) = output else { return Vec::new(); };
        String::from_utf8_lossy(&output.stdout).lines().filter_map(|line| {
            let mut fields = line.splitn(4, '\t').map(str::trim);
            let id = fields.next().filter(|id| id.len() == 11)?;
            let duration = fields.next()?.parse().unwrap_or(0.0);
            let title = fields.next()?.to_owned();
            let uploader = fields.next()?.to_owned();
            Some((id.to_owned(), title, uploader, duration))
        }).collect()
    }

    pub async fn resolve_youtube_stream_by_id(video_id: &str) -> Option<String> {
        let clean_id = video_id.trim();
        if clean_id.len() != 11
            || !clean_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return None;
        }

        let stream_cache = YT_STREAM_URL_CACHE
            .get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
        if let Some((cached_url, cached_at)) = stream_cache
            .lock()
            .ok()
            .and_then(|c| c.get(clean_id).cloned())
        {
            if cached_at.elapsed() < std::time::Duration::from_secs(3600) {
                return Some(cached_url);
            }
        }

        // Give the HTTP resolver a head start without making yt-dlp wait through every rejected format.
        let http = Self::fetch_innertube_audio_url(Self::yt_http_client(), clean_id);
        let yt_dlp = async {
            tokio::time::sleep(std::time::Duration::from_millis(350)).await;
            Self::resolve_ytdlp_stream(clean_id).await
        };
        tokio::pin!(http, yt_dlp);
        let resolved = tokio::select! {
            result = &mut http => match result {
                Some(url) => Some(url),
                None => yt_dlp.await,
            },
            result = &mut yt_dlp => match result {
                Some(url) => Some(url),
                None => http.await,
            },
        }?;
        if let Ok(mut cache) = stream_cache.lock() {
            cache.retain(|_, (_, ts)| ts.elapsed() < std::time::Duration::from_secs(7200));
            if cache.len() >= 256 {
                if let Some(oldest_key) = cache
                    .iter()
                    .min_by_key(|(_, (_, ts))| *ts)
                    .map(|(k, _)| k.clone())
                {
                    cache.remove(&oldest_key);
                }
            }
            cache.insert(
                clean_id.to_string(),
                (resolved.clone(), std::time::Instant::now()),
            );
        }
        Some(resolved)
    }

    pub async fn resolve_official_youtube_stream(
        &self,
        artist: &str,
        title: &str,
        duration_ms: u64,
    ) -> Option<String> {
        if artist.is_empty() && title.is_empty() {
            return None;
        }

        let clean_title = title.trim();
        let clean_artist = artist.trim();
        let search_text = if !clean_artist.is_empty() && !clean_title.is_empty() {
            format!("{} {}", clean_artist, clean_title)
        } else {
            clean_title.to_string()
        };

        let cache_key = format!(
            "{}|{}|{}",
            clean_artist.to_lowercase(),
            clean_title.to_lowercase(),
            duration_ms
        );
        let yt_cache = YT_SEARCH_CACHE
            .get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
        let mut attempted = std::collections::HashSet::new();
        if let Some((cached_id, cached_at)) = yt_cache
            .lock()
            .ok()
            .and_then(|c| c.get(&cache_key).cloned())
        {
            if cached_at.elapsed() < std::time::Duration::from_secs(6 * 3600) {
                if let Some(raw_url) = Self::resolve_youtube_stream_by_id(&cached_id).await {
                    return crate::auth_server::register_youtube_stream(&raw_url);
                }
                attempted.insert(cached_id);
            }
        }

        let target_sec = duration_ms as f64 / 1000.0;
        let lower_orig_title = clean_title.to_lowercase();
        let lower_orig_artist = clean_artist.to_lowercase();
        let mut candidates = Vec::new();

        // 1. Fast path (~200-350ms): YouTube Web Innertube search returns exact channel & duration.
        for (vid_id, v_title, owner, dur_sec) in Self::search_youtube_web(&self.http, &search_text).await {
            if let Some(score) = Self::score_youtube_candidate(
                &lower_orig_artist,
                &lower_orig_title,
                target_sec,
                &v_title,
                &owner,
                dur_sec,
            ) {
                candidates.push((score, vid_id, v_title, owner));
            }
        }

        // 2. Secondary fast path: YouTube Music Innertube HTTP API.
        if candidates.is_empty() {
            let ytm_hits = crate::multi_providers::MultiProviders::search_youtube_music(
                &self.http,
                &search_text,
            )
            .await;
            for hit in ytm_hits {
                let Some(vid_id) = hit.id.as_str().map(str::trim).filter(|s| s.len() == 11) else {
                    continue;
                };
                let dur_sec = hit.duration_ms as f64 / 1000.0;
                if let Some(score) = Self::score_youtube_candidate(
                    &lower_orig_artist,
                    &lower_orig_title,
                    target_sec,
                    &hit.title,
                    &hit.artist,
                    dur_sec,
                ) {
                    candidates.push((score, vid_id.to_string(), hit.title, hit.artist));
                }
            }
        }

        // A search hit can have no playable media. Try distinct recordings, keeping
        // the original title and artist on subsequent attempts.
        for use_ytdlp in [false, true] {
            if use_ytdlp {
                for (id, title, owner, duration) in Self::search_youtube_with_yt_dlp(&search_text).await {
                    if let Some(score) = Self::score_youtube_candidate(
                        &lower_orig_artist, &lower_orig_title, target_sec, &title, &owner, duration,
                    ) {
                        candidates.push((score, id, title, owner));
                    }
                }
            }
            candidates.sort_by_key(|(score, ..)| std::cmp::Reverse(*score));
            for (_, id, title, owner) in candidates.drain(..) {
                if attempted.contains(&id) { continue; }
                if !attempted.is_empty() {
                    let name = title.to_lowercase();
                    if !name.contains(&lower_orig_title) || !(name.contains(&lower_orig_artist)
                        || owner.to_lowercase().contains(&lower_orig_artist)) {
                        continue;
                    }
                }
                if let Some(url) = Self::resolve_youtube_stream_by_id(&id).await {
                    let stream = crate::auth_server::register_youtube_stream(&url)?;
                    if let Ok(mut cache) = yt_cache.lock() {
                        cache.retain(|_, (_, ts)| ts.elapsed() < std::time::Duration::from_secs(21600));
                        if cache.len() >= 512 {
                            if let Some(oldest_key) = cache
                                .iter()
                                .min_by_key(|(_, (_, ts))| *ts)
                                .map(|(k, _)| k.clone())
                            {
                                cache.remove(&oldest_key);
                            }
                        }
                        cache.insert(cache_key, (id, std::time::Instant::now()));
                    }
                    return Some(stream);
                }
                attempted.insert(id);
                if attempted.len() >= 3 { return None; }
            }
        }
        None
    }







    async fn public_track_request(
        &self,
        url: &str,
        auth: &mut Option<&str>,
    ) -> Result<reqwest::Response, reqwest::Error> {
        let request = || {
            self.http.get(url)
                .header("Origin", "https://soundcloud.com")
                .header("Referer", "https://soundcloud.com/")
        };
        if let Some(header) = *auth {
            let response = request().header("Authorization", header).send().await?;
            if response.status() != reqwest::StatusCode::UNAUTHORIZED {
                return Ok(response);
            }
            // Public track requests can continue without an expired session.
            *auth = None;
        }
        request().send().await
    }

    async fn public_v2_get_json(&self, base_url_without_client_id: &str) -> Result<Value, String> {
        let cfg = self.load_config();
        let initial_cid = self.get_client_id().await;
        let mut client_ids = std::collections::VecDeque::from([initial_cid]);
        if client_ids.front().is_some_and(|id| id != DEFAULT_CLIENT_ID) {
            client_ids.push_back(DEFAULT_CLIENT_ID.to_string());
        }
        let mut refreshed_client_id = false;
        let session_auth = self.auth_header(&cfg);
        let mut auth = session_auth.as_deref();
        let sep = if base_url_without_client_id.contains('?') { '&' } else { '?' };
        let mut last_err = "Request failed".to_string();

        while let Some(cid) = client_ids.pop_front() {
            let url = format!("{}{}client_id={}", base_url_without_client_id, sep, cid);
            let res = match self.public_track_request(&url, &mut auth).await {
                Ok(res) => res,
                Err(e) => {
                    last_err = e.to_string();
                    continue;
                }
            };

            if res.status().is_success() {
                return res.json::<Value>().await.map_err(|e| e.to_string());
            }

            let st = res.status().as_u16();
            last_err = format!("HTTP {}", res.status());
            if st == 429 {
                return Err(last_err);
            }
            if (st == 401 || st == 403) && !refreshed_client_id {
                refreshed_client_id = true;
                if let Some(fresh_cid) = self.refresh_dynamic_client_id().await {
                    if fresh_cid != cid && !client_ids.contains(&fresh_cid) {
                        client_ids.push_front(fresh_cid);
                    }
                }
            }
        }

        Err(last_err)
    }

    fn restricted_track(track: &Value) -> bool {
        matches!(track["policy"].as_str(), Some("SNIP" | "BLOCK"))
            || track["monetization_model"]
                .as_str()
                .is_some_and(|m| m.starts_with("SUB_"))
    }

    fn same_recording(original: &Value, candidate: &Value, allow_shared_credits: bool) -> bool {
        let (Some(id), Some(other)) = (original["id"].as_u64(), candidate["id"].as_u64()) else {
            return false;
        };
        let (Some(ms), Some(other_ms)) = (original["duration"].as_u64(), candidate["duration"].as_u64())
        else {
            return false;
        };
        if id == other || ms == 0 || ms.abs_diff(other_ms) > 1500 || Self::restricted_track(candidate) {
            return false;
        }
        let key = |value: &Value| {
            let mut out = String::new();
            for c in value
                .as_str()
                .unwrap_or_default()
                .to_lowercase()
                .chars()
                .filter(|c| c.is_alphanumeric())
            {
                // A temperature suffix may use the Latin or Cyrillic letter C.
                let after_number = out.as_bytes().last().is_some_and(u8::is_ascii_digit);
                out.push(if after_number && c == 'с' { 'c' } else { c });
            }
            out
        };
        let artist = key(&original["user"]["username"]);
        let title = key(&original["title"]);
        let other_title = key(&candidate["title"]);
        if artist.is_empty() || title.is_empty() {
            return false;
        }
        let credits = key(&original["publisher_metadata"]["artist"]);
        let credited = !credits.is_empty()
            && original["publisher_metadata"]["artist"].as_str().is_some_and(|names| {
                names.split([',', '&']).any(|name| key(&Value::from(name)) == artist)
            });
        let uploader = key(&candidate["user"]["username"]);
        let publisher = key(&candidate["publisher_metadata"]["artist"]);
        (other_title == title
            && (uploader == artist || publisher == artist
                || (allow_shared_credits && !uploader.is_empty() && ms.abs_diff(other_ms) <= 250
                    && publisher == format!("{uploader}{artist}"))))
            || other_title == format!("{artist}{title}")
            || other_title == format!("{title}{artist}")
            || (allow_shared_credits && credited && ms.abs_diff(other_ms) <= 250
                && (other_title == format!("{credits}{title}")
                    || other_title == format!("{title}{credits}")
                    || other_title == format!("{title}by{credits}")))
    }

    async fn recording_waveform(&self, track: &Value) -> Option<Vec<u8>> {
        #[derive(serde::Deserialize)]
        struct Waveform { samples: Vec<u8> }
        let url = tauri::Url::parse(track["waveform_url"].as_str()?).ok()?;
        if url.scheme() != "https" || url.host_str() != Some("wave.sndcdn.com") {
            return None;
        }
        let response = self.http.get(url).send().await.ok()?.error_for_status().ok()?;
        Some(response.json::<Waveform>().await.ok()?.samples)
    }

    fn similar_waveforms(a: &[u8], b: &[u8]) -> bool {
        if a.len() != b.len() || a.len() < 1000 {
            return false;
        }
        let variation = a.windows(2).map(|p| p[0].abs_diff(p[1]) as usize).sum::<usize>();
        let error = a.iter().zip(b).map(|(&x, &y)| x.abs_diff(y) as usize).sum::<usize>();
        variation > a.len() && error <= 2 * a.len()
    }

    async fn match_soundcloud_recording(&self, original: &Value, cid: &str, attempt: u64) -> Option<String> {
        let query = format!(
            "{} {}",
            original["user"]["username"].as_str()?,
            original["title"].as_str()?
        );
        let url = format!(
            "https://api-v2.soundcloud.com/search/tracks?q={}&limit=60&client_id={}",
            urlencoding_simple(&query),
            cid
        );
        let mut public = None;
        let response = self
            .public_track_request(&url, &mut public)
            .await
            .ok()?
            .error_for_status()
            .ok()?;
        let results = response.json::<Value>().await.ok()?;
        let mut matches: Vec<_> = results["collection"]
            .as_array()?
            .iter()
            .filter(|t| {
                Self::same_recording(original, t, true)
                    && t["media"]["transcodings"]
                        .as_array()
                        .is_some_and(|formats| formats.iter().any(Self::full_format))
            })
            .collect();
        matches.sort_by_key(|t| {
            original["duration"]
                .as_u64()
                .unwrap_or_default()
                .abs_diff(t["duration"].as_u64().unwrap_or_default())
        });
        let mut original_wave = None;
        for track in matches.into_iter().take(3) {
            // Shared credits can also identify the writer of a cover.
            if !Self::same_recording(original, track, false) {
                if original_wave.is_none() {
                    original_wave = Some(self.recording_waveform(original).await);
                }
                let Some(Some(reference)) = &original_wave else { continue };
                let Some(samples) = self.recording_waveform(track).await else { continue };
                if !Self::similar_waveforms(reference, &samples) { continue; }
            }
            let mut denied = false;
            if let Some(url) = self
                .try_track_formats(track, cid, &mut public, attempt, &mut denied)
                .await
                .ok()?
            {
                return Some(url);
            }
        }
        None
    }

    fn full_format(tc: &Value) -> bool {
        matches!(tc["format"]["protocol"].as_str(), Some("hls" | "progressive"))
            && tc["snipped"].as_bool() != Some(true)
            && tc["url"].as_str().is_some_and(is_soundcloud_api_url)
    }

    async fn try_track_formats(
        &self,
        track: &Value,
        cid: &str,
        auth: &mut Option<&str>,
        attempt: u64,
        stream_auth_failed: &mut bool,
    ) -> Result<Option<String>, String> {
        let Some(formats) = track["media"]["transcodings"].as_array() else {
            return Ok(None);
        };
        let mut unencrypted_candidates: Vec<_> = formats.iter().filter(|tc| Self::full_format(tc)).collect();
        unencrypted_candidates.sort_by_key(|tc| tc["format"]["protocol"] != "progressive");
        if attempt == 1 && unencrypted_candidates.len() > 1 {
            let primary = unencrypted_candidates.remove(0);
            unencrypted_candidates
                .sort_by_key(|tc| tc["format"]["mime_type"] == primary["format"]["mime_type"]);
            unencrypted_candidates.push(primary);
        } else if attempt >= 2 {
            return Ok(None);
        }

        for tc in unencrypted_candidates {
            let Some(raw) = tc["url"].as_str() else {
                continue;
            };
            let Ok(mut url) = tauri::Url::parse(raw) else {
                continue;
            };
            url.query_pairs_mut().append_pair("client_id", cid);
            if let Some(token) = track["track_authorization"].as_str().filter(|t| !t.is_empty()) {
                url.query_pairs_mut().append_pair("track_authorization", token);
            }
            let Ok(response) = self.public_track_request(url.as_str(), auth).await else {
                continue;
            };
            if response.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
                return Err("SoundCloud: слишком много запросов к аудиопотоку (HTTP 429)".to_string());
            }
            *stream_auth_failed |= matches!(response.status().as_u16(), 401 | 403);
            if response.status().is_success() {
                if let Ok(data) = response.json::<Value>().await {
                    if let Some(audio) = data["url"].as_str().filter(|s| !s.is_empty()) {
                        return Ok(Some(audio.to_owned()));
                    }
                }
            }
        }
        Ok(None)
    }

    pub async fn resolve_stream_url(&self, track_id: Value) -> Result<String, String> {



        let (id_str, opt_title, opt_artist, _opt_duration, opt_provider, attempt) = if let Some(obj) = track_id.as_object() {
            let id = obj.get("id").map(|v| {
                if let Some(n) = v.as_i64() {
                    n.to_string()
                } else if let Some(s) = v.as_str() {
                    s.to_string()
                } else {
                    v.to_string().trim_matches('"').to_string()
                }
            }).unwrap_or_default();
            let title = obj.get("title").and_then(|v| v.as_str()).map(|s| s.to_string());
            let artist = obj.get("artist").and_then(|v| v.as_str()).map(|s| s.to_string());
            let dur = obj.get("duration").and_then(|v| v.as_u64());
            let prov = obj.get("provider").and_then(|v| v.as_str()).map(|s| s.to_string());
            let attempt = obj.get("attempt").and_then(|v| v.as_u64()).unwrap_or(0);
            (id, title, artist, dur, prov, attempt)
        } else {
            let id = if let Some(n) = track_id.as_i64() {
                n.to_string()
            } else if let Some(s) = track_id.as_str() {
                s.to_string()
            } else {
                track_id.to_string().trim_matches('"').to_string()
            };
            (id, None, None, None, None, 0)
        };







        // 1. YouTube direct routing (provider == "youtube" or 11-char video ID)



        let is_yt_id = id_str.len() == 11 && !id_str.chars().all(|c| c.is_ascii_digit()) && !id_str.contains(' ');



        if opt_provider.as_deref() == Some("youtube") || is_yt_id {



            if is_yt_id {



                if let Some(audio_url) = Self::resolve_youtube_stream_by_id(&id_str).await {



                    let proxied = crate::auth_server::register_youtube_stream(&audio_url)
                        .ok_or_else(|| "Недопустимый адрес аудио YouTube".to_string())?;



                    return Ok(proxied);



                }



            }



            let title = opt_title.as_deref().unwrap_or("");



            let artist = opt_artist.as_deref().unwrap_or("");



            if !title.is_empty() {



                if let Some(audio_url) = self.resolve_official_youtube_stream(artist, title, _opt_duration.unwrap_or(0)).await {



                    // resolve_official_youtube_stream already returns a 127.0.0.1 proxy URL:



                    return Ok(audio_url);



                }



            }



            return Err("Не удалось получить аудиопоток YouTube Music".to_string());



        }







        // 2. Yandex Music / Spotify routing



        if opt_provider.as_deref() == Some("yandex") || opt_provider.as_deref() == Some("spotify") {



            let title = opt_title.as_deref().unwrap_or("");



            let artist = opt_artist.as_deref().unwrap_or("");



            if !title.is_empty() {



                if let Some(audio_url) = self.resolve_official_youtube_stream(artist, title, _opt_duration.unwrap_or(0)).await {



                    // resolve_official_youtube_stream already returns a 127.0.0.1 proxy URL:



                    return Ok(audio_url);



                }



            }



            return Err("Не удалось получить аудиопоток для трека".to_string());



        }







        // Always try the requested SoundCloud recording first.



        let cfg = self.load_config();
        let client_id = self.client_id_from_config(&cfg).await;
        let mut client_ids = std::collections::VecDeque::from([client_id]);
        if client_ids.front().is_some_and(|id| id != DEFAULT_CLIENT_ID) {
            client_ids.push_back(DEFAULT_CLIENT_ID.to_string());
        }
        let mut refreshed_client_id = false;
        let session_auth = self.auth_header(&cfg);
        let mut auth = session_auth.as_deref();
        let mut last_err = "No track found".to_string();
        let mut fallback_track = (opt_title, opt_artist, _opt_duration);
        let mut alternate_source = None;


        if !id_str.is_empty() && id_str.chars().all(|c| c.is_ascii_digit()) {
            while let Some(cid) = client_ids.pop_front() {
                let url = format!("https://api-v2.soundcloud.com/tracks/{}?client_id={}", id_str, cid);
                let res = match self.public_track_request(&url, &mut auth).await {
                    Ok(res) => res,
                    Err(e) => {
                        last_err = e.to_string();
                        continue;
                    }
                };

                if !res.status().is_success() {
                    let st = res.status().as_u16();
                    last_err = format!("HTTP {}", st);
                    if st == 429 {
                        return Err(format!("SoundCloud: не удалось получить аудиопоток ({last_err})"));
                    }
                    if (st == 401 || st == 403) && !refreshed_client_id {
                        refreshed_client_id = true;
                        if let Some(id) = self.refresh_dynamic_client_id().await {
                            if id != cid && !client_ids.contains(&id) {
                                client_ids.push_front(id);
                            }
                        }
                    }
                    continue;
                }

                let track: Value = match res.json().await {



                    Ok(j) => j,



                    Err(e) => {



                        last_err = e.to_string();



                        continue;



                    }



                };







                let mut stream_auth_failed = false;
                let is_restricted = Self::restricted_track(&track);
                if !is_restricted {
                    if let Some(url) = self.try_track_formats(
                        &track, &cid, &mut auth, attempt, &mut stream_auth_failed,
                    ).await? {
                        return Ok(url);
                    }
                }

                if let Some(title) = track["title"].as_str().filter(|title| !title.is_empty()) {
                    fallback_track.0 = Some(title.to_owned());
                }
                if let Some(artist) = track["user"]["username"].as_str().filter(|artist| !artist.is_empty()) {
                    fallback_track.1 = Some(artist.to_owned());
                }
                fallback_track.2 = track["duration"].as_u64().or(fallback_track.2);
                last_err = "нет доступного полного потока".to_string();
                if !stream_auth_failed {
                    if !is_restricted && attempt < 2 {
                        alternate_source = Some((track, cid));
                    }
                    break;
                }
                if !refreshed_client_id {
                    refreshed_client_id = true;
                    if let Some(id) = self.refresh_dynamic_client_id().await {
                        if id != cid && !client_ids.contains(&id) {
                            client_ids.push_front(id);
                        }
                    }
                }
            }
        }
        let (title, artist, duration) = fallback_track;
        if let Some(title) = title.filter(|title| !title.is_empty()) {
            let artist = artist.as_deref().unwrap_or("");
            let duration = duration.unwrap_or(0);
            let youtube = self.resolve_official_youtube_stream(artist, &title, duration);
            let stream = if let Some((original, cid)) = alternate_source {
                // A failed lookup must not cancel the other provider or extend its deadline.
                let alternate = tokio::time::timeout(
                    std::time::Duration::from_secs(5),
                    self.match_soundcloud_recording(&original, &cid, attempt),
                );
                tokio::pin!(youtube, alternate);
                tokio::select! {
                    Ok(Some(url)) = &mut alternate => Some(url),
                    Some(url) = &mut youtube => Some(url),
                    else => None,
                }
            } else {
                youtube.await
            };
            if let Some(stream) = stream {
                return Ok(stream);
            }
        }

        Err(format!("SoundCloud: не удалось получить аудиопоток ({})", last_err))



    }







    pub async fn login_account(&self, identifier: String, token: Option<String>) -> Result<Value, String> {
        let login = self.begin_login()?;
        let raw = identifier.trim();



        let clean = raw.strip_prefix('@').unwrap_or(raw).trim();



        let cfg = self.load_config();



        let client_id = self.get_client_id().await;







        let mut user_data: Option<Value> = None;



        let mut resolved_token: Option<String> = token.clone();







        let is_url = clean.starts_with("http://")



            || clean.starts_with("https://")



            || clean.contains("soundcloud.com");







        let is_identifier_token = !is_url && (



            clean.starts_with("eyJ")



            || clean.starts_with("2-")



            || clean.starts_with("OAuth ")



            || clean.starts_with("Bearer ")



            || (clean.contains('-') && clean.len() > 50 && !clean.contains('/') && !clean.contains('.'))



            || clean.len() > 70



        );







        if is_identifier_token {



            resolved_token = Some(clean.to_string());



        }







        // 1. If we have a token (either explicit or from identifier), ALWAYS try /me first!
        if let Some(ref tok) = resolved_token {
            let tr = tok.trim().trim_matches(&['"', '\''][..]).trim();
            if !tr.is_empty() {
                let auth_h = if tr.starts_with("OAuth ") || tr.starts_with("Bearer ") {
                    let parts: Vec<&str> = tr.splitn(2, ' ').collect();
                    if parts.len() == 2 {
                        let scheme = parts[0];
                        let raw = parts[1].trim().trim_matches(&['"', '\''][..]).trim();
                        format!("{} {}", scheme, raw)
                    } else {
                        tr.to_string()
                    }
                } else {
                    format!("OAuth {}", tr)
                };



                let url = format!("https://api-v2.soundcloud.com/me?client_id={}", client_id);



                if let Ok(res) = self.http.get(&url)



                    .header("Authorization", &auth_h)



                    .header("User-Agent", USER_AGENT)



                    .header("Origin", "https://soundcloud.com")



                    .header("Referer", "https://soundcloud.com/")



                    .send()



                    .await 



                {



                    if res.status().is_success() {



                        user_data = res.json().await.ok();



                    }



                }



            }



        }







        // 2. If no user from token and identifier is NOT a token:



        if user_data.is_none() && !is_identifier_token && !clean.is_empty() {



            // A. Numeric user ID



            if let Ok(uid_num) = clean.parse::<i64>() {



                let url = format!("https://api-v2.soundcloud.com/users/{}?client_id={}", uid_num, client_id);



                if let Ok(res) = self.http.get(&url)



                    .header("User-Agent", USER_AGENT)



                    .header("Origin", "https://soundcloud.com")



                    .header("Referer", "https://soundcloud.com/")



                    .send()



                    .await 



                {



                    if res.status().is_success() {



                        user_data = res.json().await.ok();



                    }



                }



            }







            // B. Extract username / slug if it's a URL



            let search_slug = if is_url {



                clean.trim_end_matches('/').rsplit('/').next().unwrap_or(clean)



            } else {



                clean



            };







            // C. Try resolve URL



            if user_data.is_none() {



                let direct_url = if clean.starts_with("http://") || clean.starts_with("https://") {



                    clean.to_string()



                } else if clean.contains("soundcloud.com/") {



                    format!("https://{}", clean)



                } else {



                    format!("https://soundcloud.com/{}", search_slug)



                };



                if let Ok(resolved) = self.resolve_url(&direct_url).await {



                    let kind = resolved.get("kind").and_then(|v| v.as_str()).unwrap_or("");



                    if kind == "user" {



                        user_data = Some(resolved);



                    }



                }



            }







            // D. Search users by search_slug



            if user_data.is_none() && !search_slug.is_empty() {



                let search_url = format!("https://api-v2.soundcloud.com/search/users?q={}&client_id={}&limit=10", urlencoding_simple(search_slug), client_id);



                if let Ok(res) = self.http.get(&search_url)



                    .header("User-Agent", USER_AGENT)



                    .header("Origin", "https://soundcloud.com")



                    .header("Referer", "https://soundcloud.com/")



                    .send()



                    .await 



                {



                    if res.status().is_success() {



                        if let Ok(search_res) = res.json::<Value>().await {



                            if let Some(items) = search_res.get("collection").and_then(|v| v.as_array()) {



                                let matched = items.iter().find(|u| {



                                    u.get("username").and_then(|v| v.as_str()).map(|s| s.eq_ignore_ascii_case(search_slug)).unwrap_or(false)



                                        || u.get("permalink").and_then(|v| v.as_str()).map(|s| s.eq_ignore_ascii_case(search_slug)).unwrap_or(false)



                                }).or_else(|| items.first());







                                if let Some(u) = matched {



                                    user_data = Some(u.clone());



                                }



                            }



                        }



                    }



                }



            }



        }







        let u_val = match user_data {
            Some(u) => u,
            None => {
                // A supplied token that SoundCloud rejected must never fall back to a
                // previously cached profile: doing so silently resurrects an old account.
                if resolved_token.is_some() {
                    return Err(
                        "Токен SoundCloud недействителен или истёк. Войдите в аккаунт заново."
                            .to_string(),
                    );
                }

                if !clean.is_empty() {
                    let clean_name = clean.to_string();
                    let fake_id = clean.parse::<i64>().unwrap_or(1000000);
                    serde_json::json!({
                        "id": fake_id,
                        "username": clean_name,
                        "permalink": clean_name,
                        "avatar_url": "https://a1.sndcdn.com/images/default_avatar_large.png",
                        "track_count": 0,
                        "public_favorites_count": 0,
                        "followers_count": 0,
                        "followings_count": 0
                    })
                } else if let Some(ref prof) = cfg.user_profile {
                    prof.clone()
                } else {
                    return Err("Пользователь не найден. Проверьте никнейм, ID, ссылку или токен.".to_string());
                }
            }



        };







        let account = self.update_config(Some(login), |current| {
            let id = u_val.get("id").cloned();
            if current.user_id != id {
                current.cached_likes = None;
                current.cached_mixed = None;
                current.mixed_updated_at = None;
                current.session = None;
                current.oauth_token = None;
            }
            current.user_id = id;
            current.user_profile = Some(u_val.clone());
            if let Some(tok) = resolved_token {
                let trim = |c: char| c.is_whitespace() || c == '"' || c == '\'';
                let raw = tok.trim_matches(trim);
                let token = raw.strip_prefix("OAuth ").or_else(|| raw.strip_prefix("Bearer "))
                    .unwrap_or(raw).trim_matches(trim);
                if !token.is_empty() {
                    current.oauth_token = Some(token.to_string());
                }
            }
            Ok(())
        })?;

        let likes = self.get_liked_tracks(500).await.unwrap_or_else(|_| self.load_local_likes());
        let updated_cfg = self.update_config(Some(login), |current| {
            if current.user_id != account.user_id || current.oauth_token != account.oauth_token {
                return Err("Аккаунт изменился".into());
            }
            if !likes.is_empty() {
                current.cached_likes = Some(likes.clone());
            }
            Ok(())
        })?;

        Ok(serde_json::json!({
            "profile": u_val,
            "likes": likes,
            "config": crate::public_config(updated_cfg)?
        }))



    }







    pub async fn set_oauth_token(&self, token: &str) -> Result<Value, String> {
        let clean = token.trim().trim_matches(&['"', '\''][..]).trim();
        if clean.is_empty() {
            return Err("Token is empty".to_string());
        }

        // Validate against SoundCloud first: a rejected token must never be persisted,
        // otherwise the UI keeps reporting a stale "signed in" state.
        self.login_account(String::new(), Some(clean.to_string())).await
    }

    pub async fn toggle_like(&self, mut track: FormattedTrack, should_like: bool) -> Result<Option<String>, String> {
        let id = LikesCache::track_id(&track.id);
        if track.id.is_null() || id.is_empty() {
            return Err("У трека нет идентификатора".to_string());
        }

        let cfg = {
            let mut revision = self.likes_revision.lock().unwrap_or_else(|e| e.into_inner());
            let cfg = self.load_config();
            let mut cache = self.load_likes_cache(&cfg)?;
            let account = Self::likes_account(&cfg);
            cache.account.get_or_insert_with(|| account.clone());
            let changes = cache.changes.entry(account).or_default();
            changes.retain(|change| LikesCache::track_id(&change.id) != id);
            track.liked = should_like;
            changes.insert(0, track);
            self.save_likes_cache(&cache)?;
            *revision += 1;
            cfg
        };

        // The disk write already succeeded. A later network or session error
        // must not trigger the UI's rollback path.
        Ok(self.send_like_change(&cfg, &id, should_like).await.unwrap_or_else(Some))
    }

    async fn send_like_change(&self, cfg: &AppConfig, id: &str, should_like: bool) -> Result<Option<String>, String> {
        // Persist edits before waiting for the network. Recheck after acquiring
        // the request lock so an older retry cannot undo a newer click.
        let _request_guard = self.like_requests.lock().await;
        let account = Self::likes_account(cfg);
        if account.is_empty() { return Ok(None); }
        {
            let _guard = self.likes_revision.lock().unwrap_or_else(|e| e.into_inner());
            let current = self.load_config();
            if Self::likes_account(&current) != account || current.oauth_token != cfg.oauth_token {
                return Err("Сессия SoundCloud изменилась".into());
            }
            if !self.load_likes_cache(cfg)?.changes.get(&account).into_iter().flatten()
                .any(|t| LikesCache::track_id(&t.id) == id && t.liked == should_like) {
                return Ok(None);
            }
        }
        if !id.bytes().all(|byte| byte.is_ascii_digit()) {
            return Ok(None);
        }
        let Some(saved_token) = self.auth_header(cfg) else {
            return Ok(Some("Для синхронизации войдите в SoundCloud".to_string()));
        };
        if self.is_like_rate_limited() {
            return Ok(Some("SoundCloud временно ограничил лайки (429)".to_string()));
        }

        let (user_id, token) = match self.ensure_active_user().await {
            Ok(session) => session,
            Err(err) => return Ok(Some(err)),
        };
        if saved_token != token || account != user_id.to_string() {
            return Ok(Some("Сессия SoundCloud изменилась".to_string()));
        }

        let client_id = self.get_client_id().await;
        let url = format!(
            "https://api-v2.soundcloud.com/users/{user_id}/track_likes/{id}?client_id={client_id}"
        );
        let request = if should_like {
            self.http.put(&url).body("")
        } else {
            self.http.delete(&url)
        };
        let response = request
            .header("Authorization", &token)
            .header("Origin", "https://soundcloud.com")
            .header("Referer", "https://soundcloud.com/")
            .header("Accept", "application/json, text/javascript, */*; q=0.01")
            .send()
            .await;

        let Ok(response) = response else {
            return Ok(Some("SoundCloud недоступен".to_string()));
        };
        let status = response.status().as_u16();
        let reason = match status {
            200..=299 => return Ok(None),
            404 if !should_like => return Ok(None),
            401 => "Войдите в SoundCloud заново".to_string(),
            403 => {
                if response.text().await.unwrap_or_default().to_ascii_lowercase().contains("captcha") {
                    "SoundCloud запрашивает CAPTCHA. Подтвердите действие на сайте SoundCloud".to_string()
                } else {
                    "SoundCloud отклонил изменение (403)".to_string()
                }
            }
            429 => {
                self.set_like_rate_limited(std::time::Duration::from_secs(1800));
                "SoundCloud временно ограничил лайки (429)".to_string()
            }
            _ => format!("SoundCloud отклонил изменение ({status})"),
        };
        Ok(Some(reason))
    }

    pub async fn resolve_url(&self, target_url: &str) -> Result<Value, String> {



        let cfg = self.load_config();



        let client_id = self.get_client_id().await;



        let encoded = urlencoding_simple(target_url);



        let url = format!("https://api-v2.soundcloud.com/resolve?url={}&client_id={}", encoded, client_id);







        let mut req = self.http.get(&url)



            .header("User-Agent", USER_AGENT)



            .header("Referer", "https://soundcloud.com/");



        if let Some(auth) = self.auth_header(&cfg) {



            req = req.header("Authorization", auth);



        }







        let res = req.send().await.map_err(|e| e.to_string())?;



        if res.status().is_success() {



            let data: Value = res.json().await.map_err(|e| e.to_string())?;



            Ok(data)



        } else {



            Err(format!("Resolve failed: HTTP {}", res.status()))



        }



    }







    pub async fn search_tracks(&self, query: &str) -> Result<Vec<FormattedTrack>, String> {
        self.search_tracks_with_offset(query, 0).await
    }

    pub async fn search_tracks_with_offset(&self, query: &str, offset: usize) -> Result<Vec<FormattedTrack>, String> {



        let clean = query.trim();



        // Support direct SoundCloud links (tracks, playlists, sets, artists)



        if clean.starts_with("http://") || clean.starts_with("https://") || clean.starts_with("soundcloud.com") {



            let full_url = if clean.starts_with("soundcloud.com") {



                format!("https://{}", clean)



            } else {



                clean.to_string()



            };



            if let Ok(resolved) = self.resolve_url(&full_url).await {



                let kind = resolved.get("kind").and_then(|v| v.as_str()).unwrap_or("");



                if kind == "track" {



                    return Ok(vec![Self::format_track(&resolved, false)]);



                } else if kind == "playlist" {
                    if let Some(items) = resolved.get("tracks").and_then(|v| v.as_array()) {
                        let mut missing_ids = Vec::new();
                        let mut by_id = HashMap::new();
                        for t in items {
                            if let Some(id) = t.get("id") {
                                if t.get("title").and_then(Value::as_str).is_some() {
                                    by_id.insert(id.to_string(), Self::format_track(t, false));
                                } else {
                                    missing_ids.push(id.clone());
                                }
                            }
                        }
                        for batch in missing_ids.chunks(40) {
                            if let Ok(resolved_batch) = self.resolve_tracks(batch.to_vec()).await {
                                for t in resolved_batch {
                                    by_id.insert(t.id.to_string(), t);
                                }
                            }
                        }
                        let tracks: Vec<FormattedTrack> = items.iter()
                            .filter_map(|t| by_id.get(&t.get("id")?.to_string()).cloned())
                            .collect();
                        if !tracks.is_empty() {
                            return Ok(tracks);
                        }
                    }
                }



            }



        }







        let encoded = urlencoding_simple(query);
        let url = if offset > 0 {
            format!("https://api-v2.soundcloud.com/search/tracks?q={}&limit=30&offset={}", encoded, offset)
        } else {
            format!("https://api-v2.soundcloud.com/search/tracks?q={}&limit=30", encoded)
        };
        let data = self.public_v2_get_json(&url)
            .await
            .map_err(|e| format!("Search failed: {}", e))?;
        let items = data.get("collection").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        let tracks: Vec<FormattedTrack> = items
            .into_iter()
            .filter(|t| t.get("id").is_some() && t.get("title").is_some())
            .map(|t| Self::format_track(&t, false))
            .collect();
        Ok(tracks)
    }







    pub async fn resolve_tracks(&self, ids: Vec<Value>) -> Result<Vec<FormattedTrack>, String> {



        if ids.is_empty() {



            return Ok(Vec::new());



        }



        let cfg = self.load_config();



        let client_id = self.get_client_id().await;



        let id_strs: Vec<String> = ids.iter().take(40).filter_map(|id| {



            if let Some(n) = id.as_i64() {



                Some(n.to_string())



            } else if let Some(s) = id.as_str() {



                let clean = s.trim_matches('"');



                if clean.is_empty() || clean == "null" { None } else { Some(clean.to_string()) }



            } else {



                let s = id.to_string().trim_matches('"').to_string();



                if s.is_empty() || s == "null" { None } else { Some(s) }



            }



        }).collect();







        if id_strs.is_empty() {



            return Ok(Vec::new());



        }



        let joined = id_strs.join(",");



        let url = format!("https://api-v2.soundcloud.com/tracks?ids={}&client_id={}", joined, client_id);







        let auth = self.auth_header(&cfg);
        let mut req = self.http.get(&url);
        if let Some(token) = &auth {
            req = req.header("Authorization", token);
        }

        let mut res = req.send().await.map_err(|e| e.to_string())?;
        if res.status() == reqwest::StatusCode::UNAUTHORIZED && auth.is_some() {
            res = self.http.get(&url).send().await.map_err(|e| e.to_string())?;
        }

        if res.status().is_success() {



            let items: Vec<Value> = res.json().await.map_err(|e| e.to_string())?;



            let tracks = items



                .into_iter()



                .filter(|t| t.get("id").is_some() && t.get("title").is_some())



                .map(|t| Self::format_track(&t, false))



                .collect();



            Ok(tracks)



        } else {



            Err(format!("Resolve tracks failed: HTTP {}", res.status()))



        }



    }







    pub async fn get_mixed_selections(&self) -> Result<Value, String> {



        let cfg = self.load_config();



        let client_id = self.get_client_id().await;



        let ts = std::time::SystemTime::now()



            .duration_since(std::time::UNIX_EPOCH)



            .map(|d| d.as_secs())



            .unwrap_or(0);



        let url = format!("https://api-v2.soundcloud.com/mixed-selections?client_id={}&_t={}", client_id, ts);







        let mut req = self.http.get(&url);



        if let Some(auth) = self.auth_header(&cfg) {



            req = req.header("Authorization", auth);



        }







        let res = req.send().await;



        if let Ok(r) = res {



            if r.status().is_success() {



                if let Ok(data) = r.json::<Value>().await {



                    self.update_config(None, |current| {
                        if current.oauth_token != cfg.oauth_token || current.user_id != cfg.user_id {
                            return Err("Аккаунт изменился".into());
                        }
                        current.cached_mixed = Some(data.clone());
                        current.mixed_updated_at = Some(ts);
                        Ok(())
                    })?;



                    return Ok(data);



                }



            }



        }







        if let Some(cached) = cfg.cached_mixed {



            Ok(cached)



        } else {



            Err("Failed to fetch mixed selections and no cache available".to_string())



        }



    }







    pub async fn get_system_playlist(&self, urn: &str) -> Result<Value, String> {



        let cfg = self.load_config();



        let client_id = self.get_client_id().await;



        let url = format!(



            "https://api-v2.soundcloud.com/system-playlists/{}?client_id={}",



            urlencoding_simple(urn),



            client_id



        );







        let mut req = self.http.get(&url);



        if let Some(auth) = self.auth_header(&cfg) {



            req = req.header("Authorization", auth);



        }







        let res = req.send().await.map_err(|e| e.to_string())?;



        if res.status().is_success() {



            let playlist_data: Value = res.json().await.map_err(|e| e.to_string())?;



            let tracks_val = playlist_data.get("tracks").and_then(|v| v.as_array()).cloned().unwrap_or_default();







            let mut formatted_tracks = Vec::new();



            let mut ids_to_resolve = Vec::new();







            for t in &tracks_val {



                if t.get("title").is_some() && t.get("media").is_some() {



                    formatted_tracks.push(Self::format_track(t, false));



                } else if let Some(id) = t.get("id") {



                    ids_to_resolve.push(id.clone());



                }



            }







            if !ids_to_resolve.is_empty() {



                if let Ok(resolved) = self.resolve_tracks(ids_to_resolve).await {



                    formatted_tracks.extend(resolved);



                }



            }







            if formatted_tracks.len() > 21 {



                formatted_tracks.truncate(21);



            }



            Ok(serde_json::json!({



                "playlist": playlist_data,



                "tracks": formatted_tracks



            }))



        } else {
            Err(format!("System playlist fetch failed: HTTP {}", res.status()))
        }
    }

    pub async fn get_playlist_tracks(&self, playlist_id: u64) -> Result<Vec<FormattedTrack>, String> {
        let cfg = self.load_config();
        let client_id = self.get_client_id().await;
        let url = format!(
            "https://api-v2.soundcloud.com/playlists/{}?client_id={}&representation=full",
            playlist_id, client_id
        );
        let request = || self.http.get(&url).header("User-Agent", USER_AGENT);
        let auth = self.auth_header(&cfg);
        let mut req = request();
        if let Some(token) = &auth {
            req = req.header("Authorization", token);
        }
        let mut res = req.send().await.map_err(|_| "SoundCloud недоступен".to_string())?;
        if res.status() == reqwest::StatusCode::UNAUTHORIZED && auth.is_some() {
            res = request().send().await.map_err(|_| "SoundCloud недоступен".to_string())?;
        }
        if !res.status().is_success() {
            return Err(format!("SoundCloud вернул HTTP {}", res.status()));
        }

        let playlist: Value = res.json().await.map_err(|_| "Некорректный ответ SoundCloud".to_string())?;
        let tracks = playlist.get("tracks").and_then(Value::as_array)
            .ok_or_else(|| "SoundCloud не вернул треки плейлиста".to_string())?;
        let mut missing_ids = Vec::new();
        let mut by_id = std::collections::HashMap::new();
        for track in tracks {
            if let Some(id) = track.get("id") {
                if track.get("title").and_then(Value::as_str).is_some() {
                    by_id.insert(id.to_string(), Self::format_track(track, false));
                } else {
                    missing_ids.push(id.clone());
                }
            }
        }
        for batch in missing_ids.chunks(40) {
            for track in self.resolve_tracks(batch.to_vec()).await? {
                by_id.insert(track.id.to_string(), track);
            }
        }

        Ok(tracks.iter()
            .filter_map(|track| by_id.get(&track.get("id")?.to_string()).cloned())
            .collect())
    }

    pub async fn get_user_playlists(&self) -> Result<Vec<Value>, String> {
        let cfg = self.load_config();
        let client_id = self.get_client_id().await;
        let token_opt = self.auth_header(&cfg);

        let mut active_user_id = if let Some(ref uid) = cfg.user_id {
            if let Some(n) = uid.as_i64() {
                n.to_string()
            } else if let Some(s) = uid.as_str() {
                s.to_string()
            } else {
                uid.to_string().trim_matches(&['"', '\''][..]).to_string()
            }
        } else if let Some(ref prof) = cfg.user_profile {
            prof.get("id")
                .and_then(|v| v.as_i64().map(|n| n.to_string()).or_else(|| v.as_str().map(|s| s.to_string())))
                .unwrap_or_default()
        } else if let Some(ref raw_tok) = cfg.oauth_token {
            Self::extract_user_id_from_token(raw_tok).unwrap_or_default()
        } else {
            String::new()
        };

        if active_user_id.parse::<i64>().is_err() && token_opt.is_some() {
            active_user_id = self.ensure_active_user().await?.0.to_string();
        }
        if active_user_id.parse::<i64>().is_err() {
            return Err("Подключите аккаунт SoundCloud".to_string());
        }

        let mut results = Vec::new();
        let mut seen_ids = std::collections::HashSet::new();

        let url = format!(
            "https://api-v2.soundcloud.com/users/{}/playlist_likes?client_id={}&limit=50&linked_partitioning=1",
            active_user_id, client_id
        );
        let request = || self.http.get(&url)
            .header("User-Agent", USER_AGENT)
            .header("Accept", "application/json")
            .header("Origin", "https://soundcloud.com")
            .header("Referer", "https://soundcloud.com/");

        let mut req = request();
        if let Some(ref token) = token_opt {
            req = req.header("Authorization", token);
        }
        let mut res = req.send().await.map_err(|_| "SoundCloud недоступен".to_string())?;
        if res.status() == reqwest::StatusCode::UNAUTHORIZED && token_opt.is_some() {
            res = request().send().await.map_err(|_| "SoundCloud недоступен".to_string())?;
        }
        if !res.status().is_success() {
            return Err(format!("SoundCloud вернул HTTP {}", res.status()));
        }
        let body: Value = res.json().await.map_err(|_| "Некорректный ответ SoundCloud".to_string())?;

        let collection = body.get("collection").and_then(|v| v.as_array())
            .or_else(|| body.as_array());

        if let Some(items) = collection {
            for item in items {
                let p = if item.get("playlist").is_some() {
                    item.get("playlist").unwrap()
                } else {
                    item
                };

                let pid = p.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
                if pid > 0 && !seen_ids.contains(&pid) {
                    seen_ids.insert(pid);

                    let title = p.get("title").and_then(|v| v.as_str()).unwrap_or("SoundCloud Playlist");
                    let artwork = p.get("artwork_url").and_then(|v| v.as_str())
                        .or_else(|| p.get("user").and_then(|u| u.get("avatar_url")).and_then(|v| v.as_str()))
                        .unwrap_or("");
                    let cover = artwork.replace("-large.", "-t500x500.");
                    let author = p.get("user").and_then(|u| u.get("username").or_else(|| u.get("permalink"))).and_then(|v| v.as_str()).unwrap_or("SoundCloud");
                    let track_count = p.get("track_count").and_then(|v| v.as_u64()).unwrap_or(0);
                    let dur_ms = p.get("duration").and_then(|v| v.as_u64()).unwrap_or(0);
                    let hours = dur_ms / 3600000;
                    let mins = (dur_ms % 3600000) / 60000;
                    let duration_str = if hours > 0 {
                        format!("{} ч {} мин", hours, mins)
                    } else {
                        format!("{} мин", mins)
                    };

                    let tracks_arr = p.get("tracks").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                    let mut formatted_tracks = Vec::new();
                    for t in tracks_arr {
                        if t.get("title").is_some() {
                            formatted_tracks.push(Self::format_track(&t, false));
                        }
                    }

                    results.push(serde_json::json!({
                        "id": pid.to_string(),
                        "title": title,
                        "author": author,
                        "desc": p.get("description").and_then(|v| v.as_str()).unwrap_or(""),
                        "cover": cover,
                        "track_count": if track_count > 0 { track_count } else { formatted_tracks.len() as u64 },
                        "duration_str": duration_str,
                        "tracks": formatted_tracks
                    }));
                }
            }
        }

        Ok(results)
    }







    pub async fn get_related_tracks(&self, track_id: Value) -> Result<Vec<FormattedTrack>, String> {
        let id_str = if let Some(n) = track_id.as_i64() {
            n.to_string()
        } else if let Some(s) = track_id.as_str() {
            s.trim_matches('"').to_string()
        } else {
            track_id.to_string().trim_matches('"').to_string()
        };

        if id_str.is_empty() || !id_str.chars().all(|c| c.is_ascii_digit()) {
            return Ok(Vec::new());
        }

        let url = format!("https://api-v2.soundcloud.com/tracks/{}/related?limit=50", id_str);
        let data = self.public_v2_get_json(&url)
            .await
            .map_err(|e| format!("Related tracks fetch failed: {}", e))?;
        let items = data.get("collection").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        let tracks: Vec<FormattedTrack> = items
            .into_iter()
            .filter(|t| t.get("id").is_some() && t.get("title").is_some())
            .map(|t| Self::format_track(&t, false))
            .collect();
        Ok(tracks)
    }







    async fn lrclib_get(http: &reqwest::Client, title: &str, artist: &str, dur: Option<f64>) -> Option<Value> {
        if title.is_empty() { return None; }
        let ua = "LrcLibX/1.0.0 (contact@example.com)";
        let mut q: Vec<(&str, &str)> = vec![("track_name", title), ("artist_name", artist)];
        let dur_str = dur.map(|d| (d as u64).to_string());
        if let Some(ref d) = dur_str { q.push(("duration", d.as_str())); }
        if let Ok(Ok(res)) = tokio::time::timeout(
            std::time::Duration::from_millis(1800),
            http.get("https://lrclib.net/api/get").query(&q).header("User-Agent", ua).send()
        ).await {
            if res.status().is_success() {
                return res.json::<Value>().await.ok();
            }
        }
        None
    }

    async fn lrclib_search(http: &reqwest::Client, query: &str) -> Option<Vec<Value>> {
        if query.trim().is_empty() { return None; }
        let ua = "LrcLibX/1.0.0 (contact@example.com)";
        if let Ok(Ok(res)) = tokio::time::timeout(
            std::time::Duration::from_millis(1800),
            http.get("https://lrclib.net/api/search").query(&[("q", query)]).header("User-Agent", ua).send()
        ).await {
            if res.status().is_success() {
                return res.json::<Vec<Value>>().await.ok();
            }
        }
        None
    }

    pub async fn fetch_lyrics(&self, title: String, artist: String, duration: Option<f64>) -> Result<Value, String> {
        let clean_title = title.trim().to_string();
        let clean_artist = artist.trim().to_string();

        let mut alt_artist = clean_artist.clone();
        let mut alt_title = clean_title.clone();
        if title.contains(" - ") {
            let parts: Vec<&str> = title.splitn(2, " - ").collect();
            if parts.len() == 2 {
                alt_artist = parts[0].trim().to_string();
                alt_title = parts[1].trim().to_string();
            }
        } else if title.contains(" — ") {
            let parts: Vec<&str> = title.splitn(2, " — ").collect();
            if parts.len() == 2 {
                alt_artist = parts[0].trim().to_string();
                alt_title = parts[1].trim().to_string();
            }
        } else if title.contains(" – ") {
            let parts: Vec<&str> = title.splitn(2, " – ").collect();
            if parts.len() == 2 {
                alt_artist = parts[0].trim().to_string();
                alt_title = parts[1].trim().to_string();
            }
        }

        let http = self.http.clone();
        let c_title = clean_title.clone();
        let c_artist = clean_artist.clone();
        let a_title = alt_title.clone();
        let a_artist = alt_artist.clone();
        let dur_val = duration;

        // 1. Parallel Task A: LRCLIB (concurrent exact + search)
        let lrclib_task = {
            let http = http.clone();
            let c_title = c_title.clone();
            let c_artist = c_artist.clone();
            let a_title = a_title.clone();
            let a_artist = a_artist.clone();
            async move {
                let search_q1 = format!("{} {}", c_title, c_artist).trim().to_string();
                let search_q2 = if !a_title.is_empty() && a_title != c_title {
                    format!("{} {}", a_title, a_artist).trim().to_string()
                } else {
                    c_title.clone()
                };

                let t1 = Self::lrclib_get(&http, &c_title, &c_artist, dur_val);
                let t2 = async {
                    if !a_title.is_empty() && (a_title != c_title || a_artist != c_artist) {
                        Self::lrclib_get(&http, &a_title, &a_artist, dur_val).await
                    } else {
                        None
                    }
                };
                let t3 = Self::lrclib_search(&http, &search_q1);
                let t4 = async {
                    if !search_q2.is_empty() && search_q2 != search_q1 {
                        Self::lrclib_search(&http, &search_q2).await
                    } else {
                        None
                    }
                };

                let (r1, r2, r3, r4) = tokio::join!(t1, t2, t3, t4);

                let is_synced = |v: &Value| -> bool {
                    v.get("syncedLyrics").and_then(|s| s.as_str()).map(|s| s.trim().len() > 15).unwrap_or(false)
                };
                let is_plain = |v: &Value| -> bool {
                    v.get("plainLyrics").and_then(|s| s.as_str()).map(|s| s.trim().len() > 15).unwrap_or(false)
                };
                let dur_diff = |v: &Value| -> f64 {
                    if let Some(target_dur) = dur_val {
                        if let Some(cand_dur) = v.get("duration").and_then(|d| d.as_f64()) {
                            return (cand_dur - target_dur).abs();
                        }
                    }
                    0.0
                };

                let mut candidates: Vec<Value> = r1.into_iter().chain(r2).collect();
                candidates.extend(r3.into_iter().flatten());
                candidates.extend(r4.into_iter().flatten());
                candidates.retain(|item| {
                    let title = item["trackName"].as_str().unwrap_or_default();
                    let artist = item["artistName"].as_str().unwrap_or_default();
                    let matches = |t: &str, a: &str| lyrics_identity_matches(t, title)
                        && lyrics_identity_matches(a, artist);
                    (matches(&c_title, &c_artist) || matches(&a_title, &a_artist))
                        && dur_diff(item) <= 10.0
                        && (is_synced(item) || is_plain(item) || item["instrumental"] == true)
                });
                candidates.sort_by(|a, b| is_synced(b).cmp(&is_synced(a))
                    .then_with(|| dur_diff(a).total_cmp(&dur_diff(b))));
                candidates.into_iter().next()
            }
        };

        // 2. Parallel Task B: Genius Search
        let http_g = self.http.clone();
        let g_title = if !clean_title.is_empty() { clean_title.clone() } else { title.clone() };
        let g_artist = if !clean_artist.is_empty() { clean_artist.clone() } else { artist.clone() };
        let genius_task = async move {
            Self::fetch_genius_lyrics(&http_g, &g_title, &g_artist).await
        };

        // 3. Parallel Task C: QQ Music (Tencent global synced lyrics database)
        let http_q = self.http.clone();
        let q_title = clean_title.clone();
        let q_artist = clean_artist.clone();
        let qq_task = async move {
            Self::fetch_qq_lyrics(&http_q, &q_title, &q_artist, dur_val).await
        };

        // Start all sources together, but don't wait for fallbacks when LRCLIB has synced lyrics.
        let fallback = async { tokio::join!(qq_task, genius_task) };
        tokio::pin!(lrclib_task, fallback);
        let (lrclib_res, completed_fallback) = tokio::select! {
            lrc = lrclib_task.as_mut() => (lrc, None),
            other = fallback.as_mut() => (lrclib_task.await, Some(other)),
        };

        // 1. If LRCLIB found synced lyrics, prioritize it!
        if let Some(ref lrc_data) = lrclib_res {
            if lrc_data["instrumental"] == true || lrc_data.get("syncedLyrics").and_then(|s| s.as_str()).map(|s| s.trim().len() > 15).unwrap_or(false) {
                return Ok(lrc_data.clone());
            }
        }

        let (qq_res, genius_res) = match completed_fallback {
            Some(results) => results,
            None => fallback.await,
        };

        // 2. If QQ Music found synced lyrics, prioritize it!
        if let Some(ref qq_data) = qq_res {
            if qq_data.get("syncedLyrics").and_then(|s| s.as_str()).map(|s| s.trim().len() > 15).unwrap_or(false) {
                return Ok(qq_data.clone());
            }
        }

        // 3. If Genius found lyrics, return it immediately
        if let Some(genius_lyrics) = genius_res {
            let mut obj = serde_json::Map::new();
            obj.insert("plainLyrics".to_string(), Value::String(genius_lyrics));
            obj.insert("source".to_string(), Value::String("genius".to_string()));
            obj.insert("referenceMatched".to_string(), Value::Bool(true));
            obj.insert("trackName".to_string(), Value::String(clean_title.clone()));
            obj.insert("artistName".to_string(), Value::String(clean_artist.clone()));
            return Ok(Value::Object(obj));
        }

        // 4. If LRCLIB found plain lyrics, return it
        if let Some(lrc_data) = lrclib_res {
            return Ok(lrc_data);
        }

        // 5. If QQ Music found plain lyrics, return it
        if let Some(qq_data) = qq_res {
            return Ok(qq_data);
        }

        Err("Lyrics not found".to_string())
    }

    pub async fn fetch_qq_lyrics(http: &reqwest::Client, title: &str, artist: &str, duration: Option<f64>) -> Option<Value> {
        let query = format!("{} {}", artist, title).trim().to_string();
        if query.is_empty() { return None; }

        let search_url = "https://c.y.qq.com/soso/fcgi-bin/client_search_cp";
        let res = tokio::time::timeout(
            std::time::Duration::from_millis(2500),
            http.get(search_url)
                .query(&[("w", query.as_str()), ("format", "json"), ("p", "1"), ("n", "5")])
                .header("Referer", "https://y.qq.com")
                .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
                .send()
        ).await.ok()?.ok()?;

        if !res.status().is_success() { return None; }
        let data: Value = res.json().await.ok()?;
        let songs = data.get("data")?.get("song")?.get("list")?.as_array()?;

        for song in songs {
            let Some(songmid) = song["songmid"].as_str() else { continue };
            let song_title = song["songname"].as_str().unwrap_or_default();
            let singer = song["singer"].as_array().into_iter().flatten()
                .filter_map(|s| s["name"].as_str()).find(|name| lyrics_identity_matches(artist, name));
            let Some(singer) = singer else { continue };
            if !lyrics_identity_matches(title, song_title) { continue; }
            let song_dur = song.get("interval").and_then(Value::as_f64);
            if let (Some(target_dur), Some(cand_dur)) = (duration, song_dur) {
                if (target_dur - cand_dur).abs() > 6.0 {
                    continue;
                }
            }

            let lyric_url = "https://c.y.qq.com/lyric/fcgi-bin/fcg_query_lyric_new.fcg";
            let lyr_res = tokio::time::timeout(
                std::time::Duration::from_millis(2500),
                http.get(lyric_url)
                    .query(&[("songmid", songmid), ("format", "json"), ("nobase64", "1")])
                    .header("Referer", "https://y.qq.com")
                    .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
                    .send()
            ).await.ok()?.ok()?;

            if !lyr_res.status().is_success() { continue; }
            let lyr_data: Value = lyr_res.json().await.ok()?;
            let lyric = lyr_data.get("lyric").and_then(Value::as_str)?;
            if lyric.trim().len() > 20 && lyric.contains('[') {
                let plain = lyric.lines()
                    .map(|l| if let Some(idx) = l.find(']') { l[idx + 1..].trim() } else { l.trim() })
                    .filter(|l| !l.is_empty() && !l.starts_with("[ti:") && !l.starts_with("[ar:") && !l.starts_with("[al:") && !l.starts_with("[by:") && !l.starts_with("[offset:"))
                    .collect::<Vec<_>>()
                    .join("\n");

                let mut obj = serde_json::Map::new();
                obj.insert("syncedLyrics".to_string(), Value::String(lyric.to_string()));
                obj.insert("plainLyrics".to_string(), Value::String(plain));
                obj.insert("source".to_string(), Value::String("qqmusic".to_string()));
                obj.insert("trackName".to_string(), Value::String(song_title.to_string()));
                obj.insert("artistName".to_string(), Value::String(singer.to_string()));
                obj.insert("duration".to_string(), serde_json::json!(song_dur));
                return Some(Value::Object(obj));
            }
        }
        None
    }

    pub async fn fetch_genius_lyrics(http: &reqwest::Client, title: &str, artist: &str) -> Option<String> {
        let query = format!("{} {}", artist, title).trim().to_string();
        if query.is_empty() {
            return None;
        }

        let timeout_dur = std::time::Duration::from_millis(2500);
        let search_res = tokio::time::timeout(
            timeout_dur,
            http.get("https://genius.com/api/search/multi")
                .query(&[("per_page", "5"), ("q", &query)])
                .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36")
                .send()
        ).await.ok()?.ok()?;

        if !search_res.status().is_success() {
            return None;
        }

        let search_json: Value = search_res.json().await.ok()?;
        let sections = search_json.get("response").and_then(|r| r.get("sections")).and_then(|s| s.as_array())?;
        
        let mut song_path: Option<String> = None;
        for sec in sections {
            if sec.get("type").and_then(|t| t.as_str()) == Some("song") {
                if let Some(hits) = sec.get("hits").and_then(|h| h.as_array()) {
                    for hit in hits {
                        if let Some(result) = hit.get("result") {
                            let result_title = result.get("title").and_then(Value::as_str).unwrap_or_default();
                            let result_artist = result.pointer("/primary_artist/name").and_then(Value::as_str).unwrap_or_default();
                            if !lyrics_identity_matches(title, result_title)
                                || !lyrics_identity_matches(artist, result_artist)
                            {
                                continue;
                            }
                            if let Some(path) = result.get("path").and_then(|p| p.as_str()) {
                                song_path = Some(path.to_string());
                                break;
                            }
                        }
                    }
                }
            }
            if song_path.is_some() { break; }
        }

        let song_path = song_path?;
        let song_url = format!("https://genius.com{}", song_path);

        let html_res = tokio::time::timeout(
            timeout_dur,
            http.get(&song_url)
                .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36")
                .send()
        ).await.ok()?.ok()?;

        if !html_res.status().is_success() {
            return None;
        }

        let html = html_res.text().await.ok()?;
        let marker = "data-lyrics-container=\"true\"";
        let mut search_from = 0;
        let mut lyrics = String::new();

        while let Some(pos) = html[search_from..].find(marker) {
            let abs_pos = search_from + pos;
            if let Some(tag_end) = html[abs_pos..].find('>') {
                let content_start = abs_pos + tag_end + 1;
                if let Some(div_end) = html[content_start..].find("</div>") {
                    let chunk = &html[content_start..content_start + div_end];
                    let formatted = chunk
                        .replace("<br/>", "\n")
                        .replace("<br>", "\n")
                        .replace("<br />", "\n");

                    let mut in_tag = false;
                    for ch in formatted.chars() {
                        if ch == '<' {
                            in_tag = true;
                        } else if ch == '>' {
                            in_tag = false;
                        } else if !in_tag {
                            lyrics.push(ch);
                        }
                    }
                    lyrics.push_str("\n\n");
                    search_from = content_start + div_end + 6;
                } else {
                    break;
                }
            } else {
                break;
            }
        }

        let mut cleaned = lyrics
            .replace("&#x27;", "'")
            .replace("&quot;", "\"")
            .replace("&amp;", "&")
            .replace("&nbsp;", " ")
            .replace("&apos;", "'")
            .trim()
            .to_string();

        if let Some(c_pos) = cleaned.find("Contributors") {
            if c_pos < 60 {
                if let Some(next_line) = cleaned[c_pos..].find('\n') {
                    cleaned = cleaned[c_pos + next_line..].trim().to_string();
                }
            }
        }

        if cleaned.len() > 20 {
            Some(cleaned)
        } else {
            None
        }
    }
}

fn is_soundcloud_api_url(raw: &str) -> bool {
    tauri::Url::parse(raw).is_ok_and(|url| {
        url.scheme() == "https" && url.host_str() == Some("api-v2.soundcloud.com")
            && url.port_or_known_default() == Some(443) && url.username().is_empty() && url.password().is_none()
    })
}

pub(crate) fn is_transcription_stream_url(raw: &str) -> bool {
    let Ok(url) = tauri::Url::parse(raw) else { return false; };
    if !url.username().is_empty() || url.password().is_some() { return false; }
    if crate::auth_server::is_registered_stream_url(&url) { return true; }
    url.scheme() == "https" && url.port_or_known_default() == Some(443)
        && url.host_str().is_some_and(|host| {
            host == "playback.media-streaming.soundcloud.cloud" || host.ends_with(".sndcdn.com") || host.ends_with(".dzcdn.net")
        })
}

fn default_whisper_precise() -> bool {
    false
}

fn lyrics_identity_matches(expected: &str, actual: &str) -> bool {
    let key = |value: &str| value.to_lowercase().chars()
        .filter(|c| c.is_alphanumeric()).collect::<String>();
    let expected = key(expected);
    !expected.is_empty() && expected == key(actual)
}

#[cfg(test)]
mod recording_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn alternate_requires_full_matching_recording() {
        let source = json!({"id": 1, "title":"46с", "user":{"username":"sekairotten"}, "duration":134106});
        let mut other = json!({"id": 2, "title":"SEKAIROTTEN - 46°C", "duration":134106});
        let matches = |track: &Value| SoundCloudClient::same_recording(&source, track, false);
        assert!(matches(&other));
        assert!(!matches(&source));
        for suffix in [" (cover)", " instrumental", " slowed", " remix", " preview"] {
            other["title"] = json!(format!("sekairotten - 46 C{suffix}"));
            assert!(!matches(&other));
        }
        other["title"] = json!("46с");
        assert!(!matches(&other));
        other["user"] = source["user"].clone();
        assert!(matches(&other));
        other["duration"] = json!(30000);
        assert!(!matches(&other));
        other["duration"] = source["duration"].clone();
        other["policy"] = json!("SNIP");
        assert!(!matches(&other));
    }

    #[test]
    fn alternate_accepts_exact_credits_but_rejects_other_versions() {
        let source = json!({"id":1,"title":"Song","duration":120000,"user":{"username":"A"},
            "publisher_metadata":{"artist":"A, B"}});
        let mut other = json!({"id":2,"title":"Song (by A, B)","duration":120002,
            "user":{"username":"Uploader"},"publisher_metadata":{"artist":"Uploader A"}});
        let matches = |track: &Value| SoundCloudClient::same_recording(&source, track, true);
        assert!(!SoundCloudClient::same_recording(&source, &other, false));
        assert!(matches(&other));
        for title in ["Song (by A, C)", "Song (by A, B) Remix", "B - Song", "Song (Instrumental)"] {
            other["title"] = json!(title);
            assert!(!matches(&other));
        }
        other["title"] = json!("Song");
        assert!(matches(&other));
        other["duration"] = json!(120500);
        assert!(!matches(&other));
        other["duration"] = json!(120000);
        other["publisher_metadata"]["artist"] = json!("Uploader Another");
        assert!(!matches(&other));
    }

    #[test]
    fn shared_credits_require_matching_audio_levels() {
        let a = [50, 90, 110, 30].repeat(450);
        assert!(SoundCloudClient::similar_waveforms(&a, &[51, 89, 110, 31].repeat(450)));
        assert!(!SoundCloudClient::similar_waveforms(&a, &[90, 50, 110, 30].repeat(450)));
        assert!(!SoundCloudClient::similar_waveforms(&a, &a[1..]));
        assert!(!SoundCloudClient::similar_waveforms(&[0; 1800], &[0; 1800]));
    }

    #[tokio::test]
    #[ignore = "requires live media services and ffmpeg"]
    async fn live_playback_check() {
        let sc = SoundCloudClient::new(std::env::var("ONYX_TEST_CONFIG").unwrap());
        let mut failed = Vec::new();
        for id in std::env::var("ONYX_TEST_TRACKS").unwrap().split(',') {
            let started = std::time::Instant::now();
            let Ok(url) = sc.resolve_stream_url(json!(id)).await else {
                failed.push(id.to_owned());
                continue;
            };
            let elapsed = started.elapsed();
            if url.starts_with("http://127.0.0.1:") {
                eprintln!("{id}: validated proxy source in {elapsed:?}, decoding requires running app");
                continue;
            }
            let audio = tokio::process::Command::new("ffmpeg")
                .args(["-nostdin", "-v", "error", "-rw_timeout", "8000000", "-i", &url,
                       "-t", "2", "-ac", "1", "-ar", "8000", "-f", "s16le", "-"])
                .output().await.unwrap();
            eprintln!("{id}: resolved in {elapsed:?}, decoded {} bytes", audio.stdout.len());
            if !audio.status.success() || audio.stdout.len() < 30000 || audio.stdout.iter().all(|b| *b == 0) {
                failed.push(id.to_owned());
            }
        }
        assert!(failed.is_empty(), "failed tracks {failed:?}");
    }

    #[test]
    fn only_full_soundcloud_formats_are_eligible() {
        let eligible = |protocol: &str, snipped: bool, url: &str| {
            SoundCloudClient::full_format(
                &json!({"format":{"protocol":protocol},"snipped":snipped,"url":url}),
            )
        };
        let api = "https://api-v2.soundcloud.com/media/test";
        assert!(eligible("hls", false, api));
        assert!(eligible("progressive", false, api));
        assert!(!eligible("hls", true, api));
        assert!(!eligible("cbc-encrypted-hls", false, api));
        assert!(!eligible("hls", false, "https://example.com/media/test"));
    }
}

#[cfg(test)]
mod whisper_tests {
    use super::*;

    #[test]
    fn lyrics_identity_requires_the_same_nonempty_name() {
        assert!(lyrics_identity_matches("AC/DC", "ac dc"));
        assert!(!lyrics_identity_matches("After Dark", "After Dark (Live)"));
        assert!(!lyrics_identity_matches("After", "After Dark"));
        assert!(!lyrics_identity_matches("", ""));
    }

    #[test]
    fn whisper_precise_defaults_to_lightweight_mode() {
        assert!(!default_whisper_precise());
    }

    #[test]
    fn whisper_language_prompt_avoids_russian_bias_on_english_tracks() {
        let (lang, prompt) = SoundCloudClient::infer_whisper_language_and_prompt(
            Some("Heart So Pure"),
            Some("Sematary"),
            None,
        );
        assert_eq!(lang, "auto");
        assert!(prompt.is_none());

        let (ru_lang, _) = SoundCloudClient::infer_whisper_language_and_prompt(
            Some("Тёмный лес"),
            Some("Артист"),
            None,
        );
        assert_eq!(ru_lang, "ru");

        let (ru_no_special_lang, _) = SoundCloudClient::infer_whisper_language_and_prompt(
            Some("Группа крови"),
            Some("Кино"),
            None,
        );
        assert_eq!(ru_no_special_lang, "ru");

        let (uk_lang, _) = SoundCloudClient::infer_whisper_language_and_prompt(
            Some("Обійми"),
            Some("Океан Ельзи"),
            None,
        );
        assert_eq!(uk_lang, "uk");
    }

    #[test]
    fn rejects_collapsed_word_times_but_accepts_fast_verses() {
        let words = |step: u64| (0_u64..7).map(|i| (String::from("word"), i * step, i * step + 1, 0.9)).collect::<Vec<_>>();
        assert!(SoundCloudClient::clustered_word_times(&words(0)));
        assert!(!SoundCloudClient::clustered_word_times(&words(10)));
    }

    #[test]
    fn whisper_rejects_a_few_words_for_a_full_song() {
        let fragment = "[00:02.00]<00:02.00>Один <00:02.50>два\n[00:04.00]<00:04.00>Три <00:04.50>четыре";
        assert!(SoundCloudClient::whisper_output_is_low_quality(fragment, 60.0));
        assert!(!SoundCloudClient::whisper_output_is_low_quality(fragment, 8.0));
        let looped_fragment = "[00:01.00]I can only hear this line\n".repeat(4);
        assert!(SoundCloudClient::whisper_output_is_low_quality(&looped_fragment, 30.0));
    }

    #[test]
    fn phrase_builder_splits_on_pauses_and_preserves_word_tags() {
        let words = vec![
            ("This".to_string(), 212, 230, 0.9),
            ("is".to_string(), 230, 266, 0.9),
            ("home".to_string(), 266, 300, 0.9),
            ("Next".to_string(), 400, 420, 0.9),
            ("line".to_string(), 420, 460, 0.9),
        ];
        let lrc = SoundCloudClient::build_phrase_lrc_from_words(&words);
        let lines: Vec<&str> = lrc.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("[00:02.12]<00:02.12>This <00:02.30>is <00:02.66>home<00:03.00>"));
        assert!(lines[1].contains("[00:04.00]<00:04.00>Next <00:04.20>line<00:04.60>"));
    }

    #[test]
    fn phrase_builder_groups_by_sentences_without_mid_sentence_chopping() {
        let words = vec![
            ("Я".to_string(), 100, 120, 0.9),
            ("иду".to_string(), 120, 150, 0.9),
            ("один.".to_string(), 200, 240, 0.9), // 0.5s breath pause inside short sentence (< 18 chars)
            ("Ночь".to_string(), 250, 280, 0.9),
            ("зовет".to_string(), 280, 320, 0.9),
            ("домой!".to_string(), 320, 360, 0.9),
        ];
        let lrc = SoundCloudClient::build_phrase_lrc_from_words(&words);
        let lines: Vec<&str> = lrc.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("Я") && lines[0].contains("один."));
        assert!(lines[1].contains("Ночь") && lines[1].contains("домой!"));
    }

    #[test]
    fn word_alignment_keeps_official_text_with_whisper_timestamps() {
        let official = "[Verse 1]\nТвоя улыбка это оргазм в квадрате\nВсё хорошо";
        let whisper = vec![
            ("Твоя".to_string(), 464, 520, 0.9),
            ("улыбка".to_string(), 520, 598, 0.9),
            ("это".to_string(), 598, 646, 0.9),
            ("оргазм".to_string(), 646, 694, 0.9),
            ("в".to_string(), 694, 710, 0.8),
            ("ходе".to_string(), 710, 740, 0.3),
            ("ради".to_string(), 740, 780, 0.3),
            ("Все".to_string(), 900, 950, 0.9),
            ("хорошо".to_string(), 950, 1020, 0.9),
        ];
        let aligned = SoundCloudClient::align_official_lyrics_to_words(official, &whisper).unwrap();
        assert!(!aligned.contains("[Verse 1]"));
        assert!(aligned.contains("в") && aligned.contains("квадрате"));
        assert!(aligned.contains("Всё"));
        assert!(aligned.contains("<00:04.64>Твоя"));
        assert!(aligned.contains("<00:09.00>Всё"));
    }

    #[test]
    fn word_alignment_succeeds_with_sparse_anchors_on_full_lyrics() {
        let official = "one two three four five\nsix seven eight nine ten\neleven twelve thirteen fourteen fifteen\nsixteen seventeen eighteen nineteen twenty";
        // 8 out of 20 words matched (40% >= 33% threshold for n >= 20)
        let whisper = vec![
            ("one".to_string(), 100, 140, 0.9),
            ("four".to_string(), 220, 260, 0.9),
            ("seven".to_string(), 340, 380, 0.9),
            ("ten".to_string(), 460, 500, 0.9),
            ("twelve".to_string(), 540, 580, 0.9),
            ("fifteen".to_string(), 660, 700, 0.9),
            ("seventeen".to_string(), 740, 780, 0.9),
            ("twenty".to_string(), 860, 900, 0.9),
        ];
        let aligned = SoundCloudClient::align_official_lyrics_to_words(official, &whisper).unwrap();
        assert!(aligned.contains("one"));
        assert!(aligned.contains("twenty"));
    }

    #[test]
    fn extract_whisper_words_remaps_vad_token_timings_and_spreads_flat_runs() {
        let json = serde_json::json!({
            "transcription": [
                {
                    "offsets": { "from": 7450, "to": 8530 },
                    "text": " Front, left.",
                    "tokens": [
                        { "text": " Front", "offsets": { "from": 1840, "to": 1840 }, "p": 0.99, "t_dtw": 212 },
                        { "text": ",", "offsets": { "from": 1930, "to": 2060 }, "p": 0.99, "t_dtw": 246 },
                        { "text": " left", "offsets": { "from": 2060, "to": 2250 }, "p": 0.99, "t_dtw": 288 },
                        { "text": ".", "offsets": { "from": 2660, "to": 2920 }, "p": 0.99, "t_dtw": 318 },
                        { "text": "[_TT_146]", "offsets": { "from": 2920, "to": 2920 }, "p": 0.5, "t_dtw": -1 }
                    ]
                },
                {
                    "offsets": { "from": 12000, "to": 14400 },
                    "text": " one two three four",
                    "tokens": [
                        { "text": " one", "offsets": { "from": 12000, "to": 12000 }, "p": 0.9, "t_dtw": -1 },
                        { "text": " two", "offsets": { "from": 12000, "to": 12000 }, "p": 0.9, "t_dtw": -1 },
                        { "text": " three", "offsets": { "from": 12000, "to": 12000 }, "p": 0.9, "t_dtw": -1 },
                        { "text": " four", "offsets": { "from": 12000, "to": 12000 }, "p": 0.9, "t_dtw": -1 }
                    ]
                }
            ]
        });

        let words = SoundCloudClient::extract_whisper_words_from_value(&json);
        assert_eq!(words.len(), 6);
        assert_eq!(words[0].0, "Front,");
        assert_eq!(words[0].1, 773);
        assert_eq!(words[1].0, "left.");
        assert_eq!(words[1].1, 849);
        assert!(words[2].1 < words[3].1 && words[3].1 < words[4].1 && words[4].1 < words[5].1);
        assert_eq!(words[2].1, 1200);
        assert!(words[5].1 < 1440);
    }
}

fn urlencoding_simple(s: &str) -> String {



    let mut out = String::new();



    for b in s.bytes() {



        match b {



            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {



                out.push(b as char);



            }



            b' ' => out.push_str("%20"),



            _ => out.push_str(&format!("%{:02X}", b)),



        }



    }



    out



}

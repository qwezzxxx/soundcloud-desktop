// One short-lived, account-scoped copy of the last playing SoundCloud track.
// No signed URLs, credentials or playlist data are persisted.
use crate::soundcloud::{is_transcription_stream_url, AppConfig, SoundCloudClient};
use serde_json::Value;
use std::{path::Path, process::Stdio, sync::Mutex, time::Duration};
use tauri::{Manager, Url};
use tokio::{process::Command, time::timeout};

const LIMIT: u64 = 24 * 1024 * 1024;
static JOB: Mutex<Option<tauri::async_runtime::JoinHandle<()>>> = Mutex::new(None);

fn numeric(value: &Value) -> Option<String> {
    let text = value
        .as_str()
        .map(str::to_owned)
        .or_else(|| value.as_u64().map(|n| n.to_string()))?;
    text.parse::<u64>().ok().map(|n| n.to_string())
}

fn key(cfg: &AppConfig, track: &Value) -> Option<String> {
    if !track["provider"]
        .as_str()
        .unwrap_or("soundcloud")
        .eq_ignore_ascii_case("soundcloud")
    {
        return None;
    }
    let owner = match &cfg.user_id {
        Some(id) => numeric(id)?,
        None => "guest".into(),
    };
    Some(format!("{}-{}.mka", owner, numeric(&track["id"])?))
}

fn cached(path: &Path) -> Option<Url> {
    let meta = path.symlink_metadata().ok()?;
    if !meta.is_file()
        || !(1..LIMIT).contains(&meta.len())
        || meta.modified().ok()?.elapsed().ok()? > Duration::from_secs(86400)
    {
        return None;
    }
    Url::from_file_path(path).ok()
}

pub fn lookup(app: &tauri::AppHandle, cfg: &AppConfig) -> Option<Value> {
    let track = cfg.session.as_ref()?.get("track")?;
    let root = app.path().app_cache_dir().ok()?.join("resume-audio");
    let url = cached(&root.join(key(cfg, track)?))?;
    Some(serde_json::json!({"id": track["id"], "url": url}))
}

pub fn cancel() {
    if let Some(job) = JOB.lock().unwrap_or_else(|e| e.into_inner()).take() {
        job.abort();
    }
}

pub fn start(app: &tauri::AppHandle, cfg: &AppConfig, slot: usize, track: &Value) {
    cancel();
    let Some(name) = key(cfg, track) else { return };
    let Some(source) = crate::linux_audio::playing_source(slot) else {
        return;
    };
    if !is_transcription_stream_url(&source) || !source.starts_with("https://") {
        return;
    }
    let Ok(root) = app.path().app_cache_dir() else {
        return;
    };
    let root = root.join("resume-audio");
    let path = root.join(name);
    if cached(&path).is_some() {
        return;
    }
    let Some(ffmpeg) = SoundCloudClient::find_ffmpeg() else {
        return;
    };
    let job = tauri::async_runtime::spawn(async move {
        if tokio::fs::create_dir_all(&root).await.is_err() {
            return;
        }
        if store(&ffmpeg, &source, "https,tls,tcp,crypto", &path)
            .await
            .is_some()
        {
            crate::log_debug("Resume audio cached".into());
        }
    });
    *JOB.lock().unwrap_or_else(|e| e.into_inner()) = Some(job);
}

async fn store(ffmpeg: &Path, source: &str, protocols: &str, path: &Path) -> Option<()> {
    let root = path.parent()?;
    let pending = tempfile::Builder::new()
        .prefix(".buffer-")
        .tempfile_in(root)
        .ok()?;
    // Remux the original audio, without re-encoding. Never publish partial data.
    let mut cmd = Command::new(ffmpeg);
    cmd.args([
        "-nostdin",
        "-v",
        "error",
        "-xerror",
        "-y",
        "-rw_timeout",
        "8000000",
        "-protocol_whitelist",
        protocols,
        "-i",
        source,
        "-map",
        "0:a:0",
        "-map_metadata",
        "-1",
        "-c:a",
        "copy",
        "-f",
        "matroska",
        "-fs",
    ])
    .arg(LIMIT.to_string())
    .arg(pending.path())
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .kill_on_drop(true);
    let status = timeout(Duration::from_secs(60), cmd.status())
        .await
        .ok()?
        .ok()?;
    if !status.success() || cached(pending.path()).is_none() {
        return None;
    }
    pending.persist(path).ok()?;
    for entry in std::fs::read_dir(root).ok()?.flatten() {
        let other = entry.path();
        let owned = other
            .file_stem()?
            .to_str()
            .and_then(|s| s.split_once('-'))
            .is_some_and(|(owner, id)| {
                (owner == "guest" || owner.parse::<u64>().is_ok()) && id.parse::<u64>().is_ok()
            });
        if owned
            && other != path
            && other.extension().is_some_and(|ext| ext == "mka")
            && entry.file_type().is_ok_and(|kind| kind.is_file())
        {
            let _ = std::fs::remove_file(other);
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn cached_audio_is_seekable_and_scoped_to_the_current_track() {
        let Some(ffmpeg) = SoundCloudClient::find_ffmpeg() else {
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let cfg = AppConfig::default();
        let name = key(&cfg, &json!({"id": 123})).unwrap();
        assert_eq!(name, key(&cfg, &json!({"id": "123"})).unwrap());
        assert!(key(&cfg, &json!({"id": 123, "provider": "youtube"})).is_none());
        let user = AppConfig {
            user_id: Some(json!(7)),
            ..AppConfig::default()
        };
        assert_ne!(name, key(&user, &json!({"id": 123})).unwrap());
        let input = dir.path().join("input.mp3");
        let output = dir.path().join(name);
        assert!(Command::new(&ffmpeg)
            .args(["-v", "error", "-f", "lavfi", "-i", "sine=duration=4"])
            .arg(&input)
            .status()
            .await
            .unwrap()
            .success());
        store(&ffmpeg, input.to_str().unwrap(), "file", &output)
            .await
            .unwrap();
        assert!(cached(&output).is_some());
        let decoded = Command::new(&ffmpeg)
            .args(["-v", "error", "-ss", "2", "-i"])
            .arg(&output)
            .args(["-t", "0.1", "-f", "s16le", "-"])
            .output()
            .await
            .unwrap();
        assert!(decoded.status.success() && !decoded.stdout.is_empty());
        let next = dir.path().join("guest-456.mka");
        assert!(store(&ffmpeg, "missing.mp3", "file", &next).await.is_none());
        assert!(cached(&output).is_some() && !next.exists());
        store(&ffmpeg, input.to_str().unwrap(), "file", &next)
            .await
            .unwrap();
        assert!(!output.exists() && cached(&next).is_some());
    }
}

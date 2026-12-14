use crate::{soundcloud, AppState};
use serde::Serialize;
use serde_json::{json, Value};
use soundcloud::{FormattedTrack, SoundCloudClient};
use std::{
    io::ErrorKind,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tauri::{AppHandle, Manager, State, Url};
use tokio::{fs, process::Command, sync::Mutex, time::timeout};

#[derive(Default)]
pub struct Downloads(Mutex<()>);

#[derive(Serialize)]
pub struct Download {
    track: FormattedTrack,
    path: PathBuf,
    file_url: Url,
}

fn library_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?
        .join("offline-library"))
}

fn directory_name(id: &Value, provider: Option<&str>) -> Result<String, String> {
    let numeric_id = id.as_u64().map(|number| number.to_string());
    let id = id
        .as_str()
        .or(numeric_id.as_deref())
        .filter(|id| !id.is_empty() && id.len() <= 80)
        .ok_or("Недопустимый идентификатор трека")?;
    let provider = provider.unwrap_or("soundcloud").to_ascii_lowercase();
    let provider = if provider.is_empty() {
        "soundcloud"
    } else {
        provider.as_str()
    };
    if provider.len() > 24 {
        return Err("Недопустимый источник трека".into());
    }
    // Encode identifiers so the same key works on case-insensitive filesystems, too.
    Ok(format!("{provider}:{id}")
        .bytes()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

async fn read_download(dir: &Path) -> Option<Download> {
    if !fs::symlink_metadata(dir).await.ok()?.is_dir() {
        return None;
    }
    let track =
        serde_json::from_slice::<FormattedTrack>(&fs::read(dir.join("track.json")).await.ok()?)
            .ok()?;
    let path = dir.join("audio.mp3");
    let metadata = fs::symlink_metadata(&path).await.ok()?;
    if !metadata.is_file() || metadata.len() == 0 {
        return None;
    }
    let file_url = Url::from_file_path(&path).ok()?;
    Some(Download {
        track,
        path,
        file_url,
    })
}

#[tauri::command]
pub async fn list_offline_tracks(app: AppHandle) -> Result<Vec<Download>, String> {
    let mut entries = match fs::read_dir(library_path(&app)?).await {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.to_string()),
    };
    let mut tracks = Vec::new();
    while let Some(entry) = entries
        .next_entry()
        .await
        .map_err(|error| error.to_string())?
    {
        if entry.file_name().to_string_lossy().starts_with('.')
            || !entry.file_type().await.is_ok_and(|kind| kind.is_dir())
        {
            continue;
        }
        if let Some(download) = read_download(&entry.path()).await {
            tracks.push(download);
        }
    }
    tracks.sort_by(|a, b| a.track.title.cmp(&b.track.title));
    Ok(tracks)
}

async fn save_audio(ffmpeg: &Path, stream: &Url, output: &Path) -> Result<(), String> {
    let protocols = if stream.scheme() == "http" {
        "http,tcp"
    } else {
        "https,tls,tcp,crypto"
    };
    let mut command = Command::new(ffmpeg);
    command
        .args([
            "-nostdin",
            "-v",
            "error",
            "-xerror",
            "-rw_timeout",
            "20000000",
            "-protocol_whitelist",
            protocols,
            "-i",
            stream.as_str(),
            "-map",
            "0:a:0",
            "-map_metadata",
            "-1",
            "-c:a",
            "libmp3lame",
            "-q:a",
            "3",
        ])
        .arg(output)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x08000000);
    let status = timeout(Duration::from_secs(900), command.status())
        .await
        .map_err(|_| "Истекло время загрузки трека")?
        .map_err(|error| format!("Не удалось запустить FFmpeg: {error}"))?;
    if !status.success() {
        return Err("Не удалось сохранить аудиопоток".into());
    }
    Ok(())
}

#[tauri::command]
pub async fn download_offline_track(
    app: AppHandle,
    state: State<'_, AppState>,
    downloads: State<'_, Downloads>,
    track: FormattedTrack,
) -> Result<Download, String> {
    let root = library_path(&app)?;
    let target = root.join(directory_name(&track.id, track.provider.as_deref())?);
    let _guard = downloads.0.lock().await;
    if let Some(download) = read_download(&target).await {
        return Ok(download);
    }
    let ffmpeg = SoundCloudClient::find_ffmpeg().ok_or("Для офлайн-загрузок требуется FFmpeg")?;
    let source = timeout(Duration::from_secs(90), state.sc.resolve_stream_url(json!({
        "id": track.id, "title": track.title, "artist": track.artist,
        "duration": track.duration_ms, "provider": track.provider.as_deref().unwrap_or("soundcloud"),
    }))).await.map_err(|_| "Истекло время поиска аудиопотока")??;
    if !soundcloud::is_transcription_stream_url(&source) {
        return Err("Этот аудиопоток недоступен для загрузки".into());
    }
    let source = Url::parse(&source).map_err(|_| "Недопустимый адрес аудиопотока")?;
    fs::create_dir_all(&root)
        .await
        .map_err(|error| error.to_string())?;
    let pending = tempfile::Builder::new()
        .prefix(".download-")
        .tempdir_in(&root)
        .map_err(|error| error.to_string())?;
    save_audio(&ffmpeg, &source, &pending.path().join("audio.mp3")).await?;
    let metadata = serde_json::to_vec(&track).map_err(|error| error.to_string())?;
    fs::write(pending.path().join("track.json"), metadata)
        .await
        .map_err(|error| error.to_string())?;
    if read_download(pending.path()).await.is_none() {
        return Err("Загруженное аудио повреждено".into());
    }
    if fs::symlink_metadata(&target)
        .await
        .is_ok_and(|entry| entry.is_dir())
    {
        for name in ["audio.mp3", "track.json"] {
            match fs::remove_file(target.join(name)).await {
                Ok(()) => {}
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(error) => return Err(error.to_string()),
            }
        }
        fs::remove_dir(&target)
            .await
            .map_err(|error| error.to_string())?;
    }
    fs::rename(pending.path(), &target)
        .await
        .map_err(|error| error.to_string())?;
    read_download(&target)
        .await
        .ok_or_else(|| "Не удалось открыть сохранённый трек".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    #[test]
    fn track_keys_are_stable_across_id_types_and_distinguish_providers() {
        let soundcloud = directory_name(&json!(42), None).unwrap();
        assert_eq!(
            soundcloud,
            directory_name(&json!("42"), Some("SoundCloud")).unwrap()
        );
        assert_ne!(
            soundcloud,
            directory_name(&json!("42"), Some("youtube")).unwrap()
        );
        assert!(directory_name(&json!("../track"), None)
            .unwrap()
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit()));
    }

    #[tokio::test]
    async fn saved_audio_can_be_reopened_after_the_stream_is_gone() {
        let Some(ffmpeg) = SoundCloudClient::find_ffmpeg() else {
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("input.mp3");
        let generator = Command::new(&ffmpeg)
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=1",
                "-c:a",
                "libmp3lame",
            ])
            .arg(&input)
            .status()
            .await
            .unwrap();
        assert!(generator.success());
        let audio = fs::read(input).await.unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            loop {
                let (mut client, _) = listener.accept().await.unwrap();
                let mut request = [0; 4096];
                let size = client.read(&mut request).await.unwrap();
                let request = String::from_utf8_lossy(&request[..size]);
                let manifest = b"#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:1\n#EXTINF:1,\nsegment.mp3\n#EXT-X-ENDLIST\n";
                let (mime, payload): (&str, &[u8]) = if request.starts_with("GET /index.m3u8 ") {
                    ("application/vnd.apple.mpegurl", manifest)
                } else {
                    ("audio/mpeg", &audio)
                };
                let header = format!("HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", payload.len());
                if client.write_all(header.as_bytes()).await.is_ok() {
                    let _ = client.write_all(payload).await;
                }
            }
        });
        let path = dir.path().join("audio.mp3");
        let stream = Url::parse(&format!("http://{address}/index.m3u8")).unwrap();
        save_audio(&ffmpeg, &stream, &path).await.unwrap();
        server.abort();
        fs::write(
            dir.path().join("track.json"),
            br#"{"id":42,"title":"Fixture"}"#,
        )
        .await
        .unwrap();
        let download = read_download(dir.path()).await.unwrap();
        assert_eq!(download.track.id, json!(42));
        assert_eq!(download.file_url.to_file_path().unwrap(), path);
        let decoded = Command::new(ffmpeg)
            .args(["-v", "error", "-i"])
            .arg(path)
            .args(["-f", "null", "-"])
            .status()
            .await
            .unwrap();
        assert!(decoded.success());
    }
}

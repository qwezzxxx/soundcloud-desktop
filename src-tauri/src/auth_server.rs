use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use crate::soundcloud::SoundCloudClient;

static HTTP_CLIENT: OnceLock<Option<reqwest::Client>> = OnceLock::new();
const AUTH_ADDRESS: &str = "127.0.0.1:49221";
static BROWSER_AUTH_REQUEST: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub(crate) fn random_ticket() -> Result<String, String> {
    let mut random = [0u8; 32];
    getrandom::fill(&mut random).map_err(|error| error.to_string())?;
    let mut nonce = String::with_capacity(random.len() * 2);
    for byte in random {
        let _ = write!(nonce, "{byte:02x}");
    }
    Ok(nonce)
}

pub fn begin_browser_login() -> Result<String, String> {
    Ok(format!("http://{AUTH_ADDRESS}/login"))
}

const STREAM_TTL: Duration = Duration::from_secs(3600);
const MAX_STREAM_TICKETS: usize = 2048;
static STREAM_TICKETS: OnceLock<Mutex<HashMap<String, (tauri::Url, Instant)>>> = OnceLock::new();
static HLS_TICKETS: OnceLock<Mutex<HashMap<String, (tauri::Url, Instant)>>> = OnceLock::new();
static HLS_HTTP_CLIENT: OnceLock<Option<reqwest::Client>> = OnceLock::new();

fn is_soundcloud_cdn_url(url: &tauri::Url) -> bool {
    url.scheme() == "https" && url.port_or_known_default() == Some(443)
        && url.username().is_empty() && url.password().is_none()
        && url.host_str().is_some_and(|host| {
            host == "sndcdn.com" || host.ends_with(".sndcdn.com")
                || host == "soundcloud.cloud" || host.ends_with(".soundcloud.cloud")
                || host == "soundcloud.com" || host.ends_with(".soundcloud.com")
        })
}

pub fn register_hls_stream(raw: &str) -> Option<String> {
    let url = tauri::Url::parse(raw).ok()?;
    if !is_soundcloud_cdn_url(&url) { return None; }
    let key = random_ticket().ok()?;
    let mut tickets = HLS_TICKETS.get_or_init(Mutex::default).lock().ok()?;
    tickets.retain(|_, (_, created)| created.elapsed() < STREAM_TTL);
    if tickets.len() >= MAX_STREAM_TICKETS {
        let oldest = tickets.iter().min_by_key(|(_, (_, created))| *created)?.0.clone();
        tickets.remove(&oldest);
    }
    tickets.insert(key.clone(), (url, Instant::now()));
    Some(format!("http://{AUTH_ADDRESS}/sc-hls?key={key}"))
}

fn hls_url_for_ticket(key: &str) -> Option<tauri::Url> {
    let tickets = HLS_TICKETS.get()?.lock().ok()?;
    let (url, created) = tickets.get(key)?;
    (created.elapsed() < STREAM_TTL).then(|| url.clone())
}

fn get_hls_http_client() -> Option<&'static reqwest::Client> {
    HLS_HTTP_CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .tcp_keepalive(std::time::Duration::from_secs(60))
            .timeout(Duration::from_secs(45))
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                if attempt.previous().len() >= 5 || !is_soundcloud_cdn_url(attempt.url()) {
                    attempt.stop()
                } else {
                    attempt.follow()
                }
            }))
            .build()
            .ok()
    }).as_ref()
}

fn is_youtube_media_url(url: &tauri::Url) -> bool {
    url.scheme() == "https" && url.port_or_known_default() == Some(443)
        && url.username().is_empty() && url.password().is_none()
        && url.host_str().is_some_and(|host| host == "googlevideo.com" || host.ends_with(".googlevideo.com"))
}

pub fn register_youtube_stream(raw: &str) -> Option<String> {
    let url = tauri::Url::parse(raw).ok()?;
    if !is_youtube_media_url(&url) { return None; }
    let key = random_ticket().ok()?;
    let mut tickets = STREAM_TICKETS.get_or_init(Mutex::default).lock().ok()?;
    tickets.retain(|_, (_, created)| created.elapsed() < STREAM_TTL);
    if tickets.len() >= MAX_STREAM_TICKETS {
        let oldest = tickets.iter().min_by_key(|(_, (_, created))| *created)?.0.clone();
        tickets.remove(&oldest);
    }
    tickets.insert(key.clone(), (url, Instant::now()));
    Some(format!("http://{AUTH_ADDRESS}/stream?key={key}"))
}

pub fn is_registered_stream_url(url: &tauri::Url) -> bool {
    url.scheme() == "http" && url.host_str() == Some("127.0.0.1") && url.port() == Some(49221)
        && url.path() == "/stream" && url.query().and_then(|query| query.strip_prefix("key=")).is_some_and(|key| stream_url_for_ticket(key).is_some())
}

fn stream_url_for_ticket(key: &str) -> Option<tauri::Url> {
    let tickets = STREAM_TICKETS.get()?.lock().ok()?;
    let (url, created) = tickets.get(key)?;
    (created.elapsed() < STREAM_TTL).then(|| url.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proxy_accepts_only_registered_youtube_media() {
        for rejected in [
            "http://127.0.0.1:8080/admin",
            "https://googlevideo.com.example.org/audio",
            "http://rr1.googlevideo.com/audio",
            "https://rr1.googlevideo.com:8080/audio",
            "https://name@rr1.googlevideo.com/audio",
        ] {
            assert!(register_youtube_stream(rejected).is_none(), "{rejected}");
        }
        let ticket = register_youtube_stream("https://rr1.googlevideo.com/audio").unwrap();
        let url = tauri::Url::parse(&ticket).unwrap();
        assert!(is_registered_stream_url(&url));
        assert!(!ticket.contains("googlevideo.com"));
        for rejected in [
            "http://127.0.0.1:49221/stream?key=guessed",
            "http://127.0.0.1:49221/stream?url=http://127.0.0.1/",
        ] {
            assert!(!is_registered_stream_url(&tauri::Url::parse(rejected).unwrap()));
        }
    }
}

fn get_http_client() -> Option<&'static reqwest::Client> {
    HTTP_CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .tcp_keepalive(std::time::Duration::from_secs(60))
            .timeout(Duration::from_secs(45))
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                if attempt.previous().len() >= 5 || !is_youtube_media_url(attempt.url()) {
                    attempt.stop()
                } else {
                    attempt.follow()
                }
            }))
            .build()
            .ok()
    }).as_ref()
}

pub fn start_auth_server(sc: Arc<SoundCloudClient>, app: AppHandle) {
    std::thread::spawn(move || {
        let rt = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
            Ok(rt) => rt,
            Err(e) => {
                eprintln!("Auth server runtime init error: {}", e);
                return;
            }
        };

        rt.block_on(async move {
            let listener = match TcpListener::bind(AUTH_ADDRESS).await {
                Ok(l) => l,
                Err(e) => {
                    eprintln!("Auth server bind failed: {}", e);
                    return;
                }
            };

            let connections = Arc::new(tokio::sync::Semaphore::new(64));
            loop {
                if let Ok((mut stream, _)) = listener.accept().await {
                    let Ok(permit) = connections.clone().try_acquire_owned() else { continue; };
                    let sc_ref = sc.clone();
                    let app = app.clone();
                    tokio::spawn(async move {
                        let _permit = permit;
                        let mut buffer = [0u8; 16384];
                    if let Ok(Some((bytes_read, headers_end))) =
                        tokio::time::timeout(Duration::from_secs(5), read_headers(&mut stream, &mut buffer)).await
                    {
                        let request_str = String::from_utf8_lossy(&buffer[..headers_end]);
                        let first_line = request_str.lines().next().unwrap_or("");
                        let parts: Vec<&str> = first_line.split_whitespace().collect();
                        if parts.len() < 2 {
                            return;
                        }

                        let method = parts[0];
                        let path = parts[1];

                        let host = request_header(&request_str, "Host");
                        if !matches!(host, Some("127.0.0.1:49221" | "localhost:49221" | "127.0.0.1" | "localhost")) {
                            write_empty(&mut stream, "403 Forbidden").await;
                            return;
                        }

                        match (method, path) {
                            ("GET" | "HEAD" | "OPTIONS", path) if path.starts_with("/stream?key=") => {
                                serve_stream(&mut stream, method, path, &request_str).await;
                            }
                            ("GET" | "HEAD" | "OPTIONS", path) if path.starts_with("/sc-hls?key=") => {
                                serve_hls_stream(&mut stream, method, path, &request_str).await;
                            }
                            ("GET", path) if path == "/" || path == "/login" || path.starts_with("/login") => {
                                write_login_page(&mut stream, "200 OK", LOGIN_STEPS).await;
                            }
                            ("GET", path) if path.starts_with("/auth") => {
                                let token = if let Some(idx) = path.find("token=") {
                                    let raw = &path[idx + 6..];
                                    let end = raw.find('&').unwrap_or(raw.len());
                                    urldecode(&raw[..end])
                                } else {
                                    String::new()
                                };
                                let trimmed = token.trim();
                                if trimmed.len() >= 10 {
                                    let _request = BROWSER_AUTH_REQUEST.lock().await;
                                    match sc_ref.set_oauth_token(trimmed).await {
                                        Ok(data) => {
                                            let _ = app.emit("sc_auth_success", data);
                                            write_login_notice(&mut stream, "200 OK", "Аккаунт подключён", "Закройте вкладку и вернитесь в ONYX.").await;
                                        }
                                        Err(_) => {
                                            let message = "SoundCloud отклонил токен. Проверьте правильность и попробуйте ещё раз.";
                                            let _ = app.emit("sc_auth_error", message);
                                            write_login_notice(&mut stream, "401 Unauthorized", "Подключение прервано", message).await;
                                        }
                                    }
                                } else {
                                    write_login_page(&mut stream, "400 Bad Request", "Не указан токен авторизации.").await;
                                }
                            }
                            ("POST", "/auth") => {
                                let length = request_header(&request_str, "Content-Length")
                                    .and_then(|length| length.parse::<usize>().ok())
                                    .filter(|&length| length <= 8192);
                                let Some(end) = length.and_then(|length| headers_end.checked_add(length))
                                    .filter(|&end| end > headers_end && end <= buffer.len())
                                else {
                                    write_login_page(&mut stream, "400 Bad Request", "Неверный запрос подключения.").await;
                                    return;
                                };
                                if bytes_read < end
                                    && !matches!(
                                        tokio::time::timeout(Duration::from_secs(5), stream.read_exact(&mut buffer[bytes_read..end])).await,
                                        Ok(Ok(_))
                                    )
                                {
                                    return;
                                }
                                let form = String::from_utf8_lossy(&buffer[headers_end..end]);
                                let field = |key| {
                                    form.split('&')
                                        .filter_map(|field| field.split_once('='))
                                        .find_map(|(name, value)| (name == key).then(|| urldecode(value)))
                                };
                                let Some(token) = field("token").filter(|value| value.trim().len() >= 10) else {
                                    write_login_page(&mut stream, "400 Bad Request", "Войдите в SoundCloud и повторите подключение.").await;
                                    return;
                                };
                                let _request = BROWSER_AUTH_REQUEST.lock().await;
                                match sc_ref.set_oauth_token(token.trim()).await {
                                    Ok(data) => {
                                        let _ = app.emit("sc_auth_success", data);
                                        write_login_notice(&mut stream, "200 OK", "Аккаунт подключён", "Закройте вкладку и вернитесь в ONYX.").await;
                                    }
                                    Err(_) => {
                                        let message = "SoundCloud отклонил токен. Проверьте правильность и попробуйте ещё раз.";
                                        let _ = app.emit("sc_auth_error", message);
                                        write_login_notice(&mut stream, "401 Unauthorized", "Подключение прервано", message).await;
                                    }
                                }
                            }
                            _ => write_login_page(&mut stream, "404 Not Found", "Страница не найдена.").await,
                        }
                    }
                });
            }
        }
        });
    });
}

async fn write_empty(stream: &mut TcpStream, status: &str) {
    let response = format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    let _ = stream.write_all(response.as_bytes()).await;
}

async fn serve_stream(stream: &mut TcpStream, method: &str, path: &str, headers: &str) {
    let key = path["/stream?key=".len()..].split('&').next().unwrap_or("");
    let Some(url) = stream_url_for_ticket(key) else {
        write_empty(stream, "404 Not Found").await;
        return;
    };
    let origin = request_header(headers, "Origin").filter(|origin| {
        matches!(*origin, "http://tauri.localhost" | "https://tauri.localhost" | "tauri://localhost")
    });
    let cors = origin.map(|origin| format!("Access-Control-Allow-Origin: {origin}\r\nVary: Origin\r\n")).unwrap_or_default();
    if method == "OPTIONS" {
        if origin.is_none() {
            write_empty(stream, "403 Forbidden").await;
            return;
        }
        let response = format!("HTTP/1.1 204 No Content\r\n{cors}Access-Control-Allow-Methods: GET, HEAD, OPTIONS\r\nAccess-Control-Allow-Headers: Range\r\nConnection: close\r\n\r\n");
        let _ = stream.write_all(response.as_bytes()).await;
        return;
    }

    let Some(client) = get_http_client() else {
        write_empty(stream, "502 Bad Gateway").await;
        return;
    };
    let mut request = if method == "HEAD" { client.head(url.clone()) } else { client.get(url.clone()) };
    request = request.header(reqwest::header::USER_AGENT, "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/151.0.0.0 Safari/537.36");
    if let Some(range) = request_header(headers, "Range") {
        request = request.header(reqwest::header::RANGE, range);
    }
    let Ok(mut response) = request.send().await else {
        write_empty(stream, "502 Bad Gateway").await;
        return;
    };
    let status = match response.status().as_u16() {
        200 => "200 OK",
        206 => "206 Partial Content",
        416 => "416 Range Not Satisfiable",
        code @ (403 | 404 | 410) => {
            if let Some(tickets) = STREAM_TICKETS.get() {
                if let Ok(mut map) = tickets.lock() {
                    map.remove(key);
                }
            }
            crate::soundcloud::SoundCloudClient::invalidate_youtube_stream_url(url.as_str());
            let _ = code;
            write_empty(stream, "502 Bad Gateway").await;
            return;
        }
        _ => {
            write_empty(stream, "502 Bad Gateway").await;
            return;
        }
    };
    let media_type = response.headers().get(reqwest::header::CONTENT_TYPE).and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .map(|value| value.trim().to_ascii_lowercase())
        .filter(|value| value.starts_with("audio/") || value == "application/octet-stream");
    if media_type.is_none() && response.status().is_success() {
        write_empty(stream, "502 Bad Gateway").await;
        return;
    }
    let media_type = media_type.unwrap_or_else(|| "application/octet-stream".to_string());
    let mut head = format!("HTTP/1.1 {status}\r\n{cors}Content-Type: {media_type}\r\nX-Content-Type-Options: nosniff\r\nAccept-Ranges: bytes\r\nConnection: close\r\n");
    for name in [reqwest::header::CONTENT_LENGTH, reqwest::header::CONTENT_RANGE] {
        if let Some(value) = response.headers().get(&name).and_then(|value| value.to_str().ok()) {
            let _ = write!(head, "{name}: {value}\r\n");
        }
    }
    head.push_str("\r\n");
    if stream.write_all(head.as_bytes()).await.is_err() || method == "HEAD" { return; }
    while let Ok(Some(chunk)) = response.chunk().await {
        if stream.write_all(&chunk).await.is_err() { break; }
    }
}


async fn read_headers(stream: &mut TcpStream, buffer: &mut [u8]) -> Option<(usize, usize)> {
    let mut bytes_read = 0;
    loop {
        let count = stream.read(&mut buffer[bytes_read..]).await.ok()?;
        if count == 0 {
            return None;
        }
        bytes_read += count;
        if let Some(end) = buffer[..bytes_read].windows(4).position(|bytes| bytes == b"\r\n\r\n") {
            return Some((bytes_read, end + 4));
        }
    }
}

fn request_header<'a>(headers: &'a str, key: &str) -> Option<&'a str> {
    headers.lines()
        .filter_map(|line| line.split_once(':'))
        .find_map(|(name, value)| name.eq_ignore_ascii_case(key).then(|| value.trim()))
}

async fn write_login_notice(stream: &mut TcpStream, status: &str, title: &str, message: &str) {
    let body = format!(
        r#"<main class="result"><div class="brand">ONYX</div><h1>{title}</h1><p>{message}</p></main>"#
    );
    write_login_page(stream, status, &body).await;
}

async fn write_login_page(stream: &mut TcpStream, status: &str, body: &str) {
    let page = format!("{LOGIN_HEAD}{body}</body></html>");
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Frame-Options: DENY\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
        page.len()
    );
    let _ = stream.write_all(response.as_bytes()).await;
}

const LOGIN_HEAD: &str = r#"<!doctype html>
<html lang="ru">
<head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width,initial-scale=1">
    <title>SoundCloud · ONYX</title>
    <style>
        :root {
            color-scheme: dark;
            --text: #f5f4ef;
            --muted: #b5b4ae;
            --edge: #42433f;
            font: 15px/1.5 Inter, "Segoe UI", sans-serif;
        }
        * { box-sizing: border-box; }
        body {
            margin: 0; min-height: 100vh; min-height: 100svh; display: grid; place-items: center;
            padding: clamp(14px, 4vw, 48px); color: var(--text);
            background: radial-gradient(ellipse at 48% 24%, #23252d, transparent 68%), #101114;
        }
        main { width: min(780px, 100%); min-width: 0; }
        .connect, .result {
            border: 1px solid #383a42; border-radius: 21px; overflow: hidden;
            background: #1b1c21; box-shadow: 0 28px 80px #0005;
        }
        .intro {
            position: relative; isolation: isolate; overflow: hidden; padding: 28px clamp(20px, 4vw, 38px) 25px;
            background: linear-gradient(110deg, #25262d 20%, #2a2d37 73%, #40434c); border-bottom: 1px solid #363840;
        }
        .intro::after {
            content: ""; position: absolute; z-index: -1; right: -35px; top: -70px;
            width: 40%; height: 165px; transform: skewX(-32deg) rotate(-8deg);
            background: repeating-linear-gradient(90deg, #788ac000, #788ac044 19px, #f4f6ff 20px, #adbbdb 22px);
            mask-image: linear-gradient(175deg, black 68%, transparent);
        }
        .brand { display: flex; align-items: center; gap: 10px; font: 750 14px/1 Inter, "Segoe UI", sans-serif; letter-spacing: .16em; }
        .brand img { width: 36px; height: 36px; border-radius: 10px; }
        h1 { margin: 20px 0 6px; font-size: clamp(29px, 4.2vw, 40px); line-height: 1.1; letter-spacing: -.045em; font-weight: 650; }
        p { color: #bcbcc5; margin: 0; }
        .instructions { padding: 0 clamp(18px, 4vw, 38px); }
        ol { list-style: none; counter-reset: steps; margin: 0; padding: 0; }
        li { counter-increment: steps; display: grid; grid-template-columns: 28px minmax(0, 1fr); gap: 14px; padding: 23px 0; }
        li + li { border-top: 1px solid #33343c; }
        li::before {
            content: counter(steps); display: grid; place-items: center; height: 28px;
            border: 1px solid #45464f; border-radius: 9px; color: #dedfe5; background: #2b2c33; font: 600 13px/1 Inter, sans-serif;
        }
        li > div { display: grid; grid-template-columns: minmax(0,1fr) auto; align-items: start; column-gap: 22px; }
        h2 { margin: 1px 0 4px; font-size: 18px; line-height: 1.35; letter-spacing: -.02em; }
        li p { grid-column: 1; font-size: 14px; }
        li .button { grid-row: 1 / 3; grid-column: 2; align-self: center; margin: 0; }
        .button {
            display: inline-flex; align-items: center; justify-content: center; gap: 16px;
            margin-top: 16px; padding: 10px 17px; border: 1px solid transparent; border-radius: 6px;
            background: var(--text); color: #171815; font: 650 14px/1.5 Inter, "Segoe UI", sans-serif;
            text-decoration: none; cursor: pointer;
        }
        .button:hover { background: #d8d8d1; }
        .bookmark { color: var(--text); background: #282930; border: 1px dashed #84857e; cursor: grab; }
        .bookmark:hover { background: #2c2e29; }
        a:focus-visible, button:focus-visible, summary:focus-visible, input:focus-visible { outline: 2px solid white; outline-offset: 4px; }
        details { padding-bottom: 2px; border-top: 1px solid var(--edge); }
        summary { width: fit-content; padding: 18px 0; cursor: pointer; font-size: 14px; color: var(--muted); }
        details[open] { padding-bottom: 20px; }
        summary:hover { color: white; }
        kbd, code { font: .9em "IBM Plex Mono", monospace; color: #dcdcd5; }
        .token-row { display: flex; max-width: 510px; gap: 8px; margin: 12px 0; }
        .token-input { flex: 1; min-width: 0; padding: 10px; background: #20211e; color: var(--text); border: 1px solid #63655e; border-radius: 6px; }
        .hint { font-size: 12px; }
        .result { padding: 32px; max-width: 480px; }
        .result h1 { font-size: 30px; }
        @media (max-width: 660px) {
            li > div { display: block; }
            li .button { margin-top: 12px; }
            li { gap: 10px; padding: 17px 0; }
            .intro::after { width: 35%; height: 132px; }
        }
    </style>
</head>
<body>"#;

const LOGIN_STEPS: &str = r#"<main class="connect">
    <header class="intro">
        <div class="brand"><img src="data:image/webp;base64,UklGRiACAABXRUJQVlA4IBQCAACQDQCdASpQAFAAPj0cjEQiIaGT3VUMIAPEtIBrG7avKqnuP5HOMfzX8b8sa9dbYFMt8aHz9/0/cF/kv9D/znAZ/sAWv3fF8bPf726yQF9r735ejv3VOaP1+y5OteeL2r4c/kf5Km+TpIQ9Mk/IKPXRv0WLXgAA/v58lAOKPBQG7L3Wq26kWi9Gyy77sOSkXY5/vzhukj5oIxaNvHb77OsfxZqCxX1XYtuB6DXBEO7aZP3OXPbUOjjRqH9jnoMqdeYcoEONXg3kyP9cAdjWr9P4FNL/9oR5z8OdkZeuCBOPTocmjP8WgifyJ5fxT5WzccVctn2ZMuxNXYmn97mbnvz++7YY9Dl/rnf1f8eAFCcS2W40mLsa9BdQfggf5LohkKbJ38hve16HQCclsYl5BmVK/JCdbDDa2An+9u3TFe+6KlTnCk/fVStIEjbDOU/EKAY87RQ9sC2Mi0pi1EXgzXTz1964/LTeUqbNEpp2ruG/jt7eT0ubV16quf9x0hv8mtOk1JvKKM4N9+L6ZPvAVTVP6jwft7xzH0WCmphODXeVTsR3r3BY8ZD/iglEwHaCoy2j5pP+KlkrokhaI9k/oJIp5KIPsN7x6EmyFP+olOMyvsr6oTFQDsiIcOwGvtziOIWTyFnQ/yrkV9F45GKF4+hXzLPDrFLP0Ib/aCRbFwUOk5wgKHXvAu4stGeFRi/IVzoAAAAA" alt="">ONYX</div>
        <h1>Подключение SoundCloud</h1>
        <p>Ваша медиатека и любимые треки в ONYX.</p>
    </header>
    <div class="instructions">
    <ol>
        <li><div>
            <h2>Войдите в SoundCloud</h2>
            <p>Откройте сайт и войдите в свой аккаунт.</p>
            <a class="button" href="https://soundcloud.com/signin" target="_blank" rel="noopener noreferrer">Открыть SoundCloud <span aria-hidden="true">↗</span></a>
        </div></li>
        <li><div>
            <h2>Добавьте закладку</h2>
            <p>Перетащите кнопку на панель закладок. Затем откройте вкладку SoundCloud и нажмите сохранённую закладку.</p>
            <a class="button bookmark" onclick="event.preventDefault(); alert('Перетащите эту кнопку на панель закладок браузера, затем откройте soundcloud.com и нажмите её на вкладке.');" href="javascript:(function(){if(location.origin!=='https://soundcloud.com'){alert('Откройте вкладку soundcloud.com и войдите в аккаунт!');return;}var t=null;var m=document.cookie.match(/(?:^|;\s*)oauth_token=([^;]+)/);if(m&&m[1]){t=decodeURIComponent(m[1]);}if(!t){try{for(var i=0;i<localStorage.length;i++){var k=localStorage.key(i);if(k==='oauth_token'||k==='sc_oauth_token'){var v=localStorage.getItem(k);if(v&&v.length>10){t=v;break;}}}}catch(e){}}if(!t){alert('Сессия SoundCloud не найдена. Убедитесь, что вы авторизованы на soundcloud.com!');return;}window.location.href='http://127.0.0.1:49221/auth?token='+encodeURIComponent(t);})();">Подключить к ONYX</a>
            <p class="hint" style="margin-top:8px">Показать панель закладок — <kbd>Ctrl + Shift + B</kbd>.</p>
        </div></li>
    </ol>
    <details>
        <summary>Войти с помощью токена</summary>
            <p>Скопируйте oauth_token из cookies или запросов и нажмите «Войти»:</p>
            <div class="token-row">
                <input id="token-input" class="token-input" type="password" aria-label="Токен SoundCloud" autocomplete="off" placeholder="2-29... или OAuth ...">
                <button class="button" style="margin:0; cursor:pointer;" onclick="var val=document.getElementById('token-input').value.trim();if(!val){alert('Вставьте токен!');return;}window.location.href='/auth?token='+encodeURIComponent(val);">Войти</button>
            </div>
            <p class="hint">В браузере: нажмите <code>F12</code> на soundcloud.com → вкладка <code>Application</code> (Приложение) → <code>Cookies</code> → скопируйте <code>oauth_token</code>.</p>
    </details>
    </div>
</main>"#;

fn urldecode(input: &str) -> String {
    let with_spaces = input.replace('+', " ");
    urlencoding::decode(&with_spaces)
        .map(|cow| cow.into_owned())
        .unwrap_or(with_spaces)
}

async fn serve_hls_stream(stream: &mut TcpStream, method: &str, path: &str, headers: &str) {
    let key = path["/sc-hls?key=".len()..].split('&').next().unwrap_or("");
    let Some(playlist_url) = hls_url_for_ticket(key) else {
        write_empty(stream, "404 Not Found").await;
        return;
    };
    let origin = request_header(headers, "Origin").filter(|origin| {
        matches!(*origin, "http://tauri.localhost" | "https://tauri.localhost" | "tauri://localhost")
    });
    let cors = origin.map(|origin| format!("Access-Control-Allow-Origin: {origin}\r\nVary: Origin\r\n")).unwrap_or_default();
    if method == "OPTIONS" {
        if origin.is_none() {
            write_empty(stream, "403 Forbidden").await;
            return;
        }
        let response = format!("HTTP/1.1 204 No Content\r\n{cors}Access-Control-Allow-Methods: GET, HEAD, OPTIONS\r\nConnection: close\r\n\r\n");
        let _ = stream.write_all(response.as_bytes()).await;
        return;
    }

    let Some(client) = get_hls_http_client() else {
        write_empty(stream, "502 Bad Gateway").await;
        return;
    };

    let Ok(m3u_res) = client.get(playlist_url.clone()).send().await else {
        write_empty(stream, "502 Bad Gateway").await;
        return;
    };
    if !m3u_res.status().is_success() {
        write_empty(stream, "502 Bad Gateway").await;
        return;
    }
    let Ok(m3u_text) = m3u_res.text().await else {
        write_empty(stream, "502 Bad Gateway").await;
        return;
    };

    let mut urls: Vec<tauri::Url> = Vec::new();
    let mut is_mp4 = false;
    for line in m3u_text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() { continue; }
        if let Some(rest) = trimmed.strip_prefix("#EXT-X-MAP:") {
            if let Some(uri_start) = rest.find("URI=\"") {
                let after = &rest[uri_start + 5..];
                if let Some(uri_end) = after.find('"') {
                    let raw_uri = &after[..uri_end];
                    if let Ok(resolved) = playlist_url.join(raw_uri) {
                        if is_soundcloud_cdn_url(&resolved) {
                            is_mp4 = true;
                            urls.push(resolved);
                        }
                    }
                }
            }
            continue;
        }
        if trimmed.starts_with('#') { continue; }
        if let Ok(resolved) = playlist_url.join(trimmed) {
            if is_soundcloud_cdn_url(&resolved) {
                if resolved.path().ends_with(".m4s") || resolved.path().ends_with(".mp4") {
                    is_mp4 = true;
                }
                urls.push(resolved);
            }
        }
    }

    if urls.is_empty() {
        write_empty(stream, "502 Bad Gateway").await;
        return;
    }

    let content_type = if is_mp4 { "audio/mp4" } else { "audio/mpeg" };
    let head = format!(
        "HTTP/1.1 200 OK\r\n{cors}Content-Type: {content_type}\r\nX-Content-Type-Options: nosniff\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n"
    );
    if stream.write_all(head.as_bytes()).await.is_err() || method == "HEAD" {
        return;
    }

    for seg_url in urls {
        let Ok(mut seg_res) = client.get(seg_url).send().await else { break; };
        if !seg_res.status().is_success() { break; }
        while let Ok(Some(chunk)) = seg_res.chunk().await {
            if stream.write_all(&chunk).await.is_err() {
                return;
            }
        }
    }
}

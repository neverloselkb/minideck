use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::thread;
use std::time::Duration;

pub const BRIDGE_PORT: u16 = 47821;
const MAX_SSE_CLIENTS: usize = 16;
const MAX_HEADER_LINES: usize = 64;

pub fn is_allowed_origin(origin: Option<&str>) -> bool {
    let Some(raw) = origin.map(str::trim).filter(|s| !s.is_empty()) else {
        return true;
    };
    let lower = raw.to_ascii_lowercase();
    lower.starts_with("chrome-extension://")
        || lower.starts_with("extension://")
        || lower.starts_with("moz-extension://")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrowserCommandKind {
    ToggleMute,
    TogglePlayPause,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BridgeCommandPayload {
    pub id: String,
    pub command: BrowserCommandKind,
    pub site: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BridgeCommandResult {
    pub id: String,
    pub ok: bool,
    pub message: String,
    pub muted: Option<bool>,
    pub paused: Option<bool>,
}

pub fn normalize_browser_name(raw: &str) -> String {
    let lower = raw.trim().to_ascii_lowercase();
    let base = lower.strip_suffix(".exe").unwrap_or(&lower);
    match base {
        "msedge" | "edge" => "edge".to_string(),
        "chrome" | "google chrome" => "chrome".to_string(),
        "whale" => "whale".to_string(),
        "brave" => "brave".to_string(),
        "opera" => "opera".to_string(),
        "firefox" => "firefox".to_string(),
        other => other.to_string(),
    }
}

pub fn matches_browser_filter(connected_browser: &str, filter: Option<&str>) -> bool {
    let Some(raw) = filter.map(str::trim).filter(|s| !s.is_empty()) else {
        return true;
    };
    normalize_browser_name(connected_browser) == normalize_browser_name(raw)
}

pub fn parse_query_param(request_line: &str, key: &str) -> Option<String> {
    let path = request_line.split_whitespace().nth(1)?;
    let query = path.split_once('?')?.1;
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key && !v.is_empty() {
                return Some(v.to_string());
            }
        }
    }
    None
}

struct ConnectedClient {
    id: u64,
    browser: String,
    tx: mpsc::Sender<String>,
}

struct BridgeState {
    clients: Mutex<Vec<ConnectedClient>>,
    pending: Mutex<HashMap<String, mpsc::Sender<BridgeCommandResult>>>,
    next_id: AtomicU64,
}

impl BridgeState {
    fn new() -> Self {
        Self {
            clients: Mutex::new(Vec::new()),
            pending: Mutex::new(HashMap::new()),
            next_id: AtomicU64::new(1),
        }
    }
}

static BRIDGE: OnceLock<Arc<BridgeState>> = OnceLock::new();

fn bridge() -> Arc<BridgeState> {
    BRIDGE
        .get_or_init(|| Arc::new(BridgeState::new()))
        .clone()
}

pub fn start_server(app: tauri::AppHandle) {
    let state = bridge();
    thread::spawn(move || {
        let Ok(listener) = TcpListener::bind(("127.0.0.1", BRIDGE_PORT)) else {
            return;
        };
        for incoming in listener.incoming() {
            if let Ok(stream) = incoming {
                let st = state.clone();
                let app_handle = app.clone();
                thread::spawn(move || handle_connection(stream, st, app_handle));
            }
        }
    });
}

pub fn connected_browsers() -> Vec<String> {
    let state = bridge();
    let Ok(clients) = state.clients.lock() else {
        return Vec::new();
    };
    let mut names: Vec<String> = clients.iter().map(|c| c.browser.clone()).collect();
    names.sort();
    names.dedup();
    names
}

pub fn send_command(
    browser_filter: Option<&str>,
    site_filter: Option<&str>,
    command: BrowserCommandKind,
) -> Result<Option<BridgeCommandResult>, String> {
    let state = bridge();
    let matching_senders: Vec<mpsc::Sender<String>> = {
        let clients = state
            .clients
            .lock()
            .map_err(|_| "브리지 상태 잠금 오류".to_string())?;
        clients
            .iter()
            .filter(|c| matches_browser_filter(&c.browser, browser_filter))
            .map(|c| c.tx.clone())
            .collect()
    };

    if matching_senders.is_empty() {
        return Ok(None);
    }

    let req_id = format!("cmd-{}", state.next_id.fetch_add(1, Ordering::Relaxed));
    let payload = BridgeCommandPayload {
        id: req_id.clone(),
        command,
        site: site_filter
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string()),
    };
    let json = serde_json::to_string(&payload)
        .map_err(|e| format!("명령 직렬화 실패: {}", e))?;

    let (res_tx, res_rx) = mpsc::channel();
    if let Ok(mut pending) = state.pending.lock() {
        pending.insert(req_id.clone(), res_tx);
    }

    let mut sent_any = false;
    for tx in matching_senders {
        if tx.send(json.clone()).is_ok() {
            sent_any = true;
            // Send to first matching connected client to avoid duplicate toggle
            break;
        }
    }

    if !sent_any {
        if let Ok(mut pending) = state.pending.lock() {
            pending.remove(&req_id);
        }
        return Ok(None);
    }

    let result = match res_rx.recv_timeout(Duration::from_millis(2500)) {
        Ok(res) => Ok(Some(res)),
        Err(_) => Err("브라우저 확장프로그램 응답 시간이 초과되었습니다.".to_string()),
    };

    if let Ok(mut pending) = state.pending.lock() {
        pending.remove(&req_id);
    }
    result
}

fn handle_connection(mut stream: TcpStream, state: Arc<BridgeState>, app: tauri::AppHandle) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let Ok(cloned) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(cloned);

    let mut request_line = String::new();
    if reader.read_line(&mut request_line).is_err() || request_line.trim().is_empty() {
        return;
    }

    let mut content_length: usize = 0;
    let mut origin: Option<String> = None;
    let mut header_count: usize = 0;
    loop {
        header_count += 1;
        if header_count > MAX_HEADER_LINES {
            let _ = stream.write_all(
                b"HTTP/1.1 431 Request Header Fields Too Large\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
            return;
        }
        let mut line = String::new();
        if reader.read_line(&mut line).is_err() || line.len() > 8192 {
            return;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                content_length = v.trim().parse().unwrap_or(0);
            } else if k.eq_ignore_ascii_case("origin") {
                origin = Some(v.trim().to_string());
            }
        }
    }

    if !is_allowed_origin(origin.as_deref()) {
        let _ = stream.write_all(
            b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        );
        return;
    }

    let cors_header = origin
        .as_deref()
        .map(|o| format!("Access-Control-Allow-Origin: {}\r\n", o))
        .unwrap_or_default();

    let method = request_line.split_whitespace().next().unwrap_or("");
    let path = request_line.split_whitespace().nth(1).unwrap_or("");

    if method == "OPTIONS" {
        let resp = format!(
            "HTTP/1.1 204 No Content\r\n{}Access-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nConnection: close\r\n\r\n",
            cors_header
        );
        let _ = stream.write_all(resp.as_bytes());
        return;
    }

    if method == "GET" && path.starts_with("/events") {
        let browser = parse_query_param(&request_line, "browser")
            .map(|b| normalize_browser_name(&b))
            .unwrap_or_else(|| "chrome".to_string());
        handle_sse_client(stream, state, browser, &cors_header);
        return;
    }

    if method == "POST" && path.starts_with("/result") {
        let mut body = vec![0u8; content_length.min(64 * 1024)];
        if content_length > 0 && reader.read_exact(&mut body).is_err() {
            return;
        }
        if let Ok(res) = serde_json::from_slice::<BridgeCommandResult>(&body) {
            if let Ok(mut pending) = state.pending.lock() {
                if let Some(tx) = pending.remove(&res.id) {
                    let _ = tx.send(res);
                }
            }
        }
        let resp = format!(
            "HTTP/1.1 200 OK\r\n{}Content-Type: application/json\r\nContent-Length: 11\r\nConnection: close\r\n\r\n{{\"ok\":true}}",
            cors_header
        );
        let _ = stream.write_all(resp.as_bytes());
        return;
    }

    if method == "GET" && path == "/show" && origin.is_none() {
        crate::hotkeys::show_deck_window(&app);
        let resp = "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 11\r\nConnection: close\r\n\r\n{\"ok\":true}";
        let _ = stream.write_all(resp.as_bytes());
        return;
    }

    if method == "GET" && path.starts_with("/health") {
        let browsers = connected_browsers();
        let body = serde_json::to_string(&browsers).unwrap_or_else(|_| "[]".to_string());
        let resp = format!(
            "HTTP/1.1 200 OK\r\n{}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            cors_header,
            body.len(),
            body
        );
        let _ = stream.write_all(resp.as_bytes());
        return;
    }

    let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
}

fn handle_sse_client(
    mut stream: TcpStream,
    state: Arc<BridgeState>,
    browser: String,
    cors_header: &str,
) {
    if let Ok(clients) = state.clients.lock() {
        if clients.len() >= MAX_SSE_CLIENTS {
            let _ = stream.write_all(
                b"HTTP/1.1 429 Too Many Requests\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
            return;
        }
    }

    let _ = stream.set_read_timeout(None);
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

    let header = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: keep-alive\r\n{}\r\n: connected\n\n",
        cors_header
    );
    if stream.write_all(header.as_bytes()).is_err() {
        return;
    }
    let _ = stream.flush();

    let (tx, rx) = mpsc::channel::<String>();
    let client_id = state.next_id.fetch_add(1, Ordering::Relaxed);
    if let Ok(mut clients) = state.clients.lock() {
        clients.push(ConnectedClient {
            id: client_id,
            browser,
            tx,
        });
    }

    loop {
        match rx.recv_timeout(Duration::from_secs(15)) {
            Ok(payload) => {
                let frame = format!("data: {}\n\n", payload);
                if stream.write_all(frame.as_bytes()).is_err() || stream.flush().is_err() {
                    break;
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if stream.write_all(b": ping\n\n").is_err() || stream.flush().is_err() {
                    break;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }

    if let Ok(mut clients) = state.clients.lock() {
        clients.retain(|c| c.id != client_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_allowed_origin_blocks_web_origins_and_allows_extensions() {
        assert!(is_allowed_origin(None));
        assert!(is_allowed_origin(Some("chrome-extension://abcdefg")));
        assert!(is_allowed_origin(Some("extension://abcdefg")));
        assert!(is_allowed_origin(Some("moz-extension://12345")));
        assert!(!is_allowed_origin(Some("https://evil.example.com")));
        assert!(!is_allowed_origin(Some("http://localhost:8080")));
    }

    #[test]
    fn test_matches_browser_filter_handles_none_and_case_insensitive_names() {
        assert!(matches_browser_filter("chrome", None));
        assert!(matches_browser_filter("chrome", Some("")));
        assert!(matches_browser_filter("chrome", Some("Chrome")));
        assert!(matches_browser_filter("chrome", Some("chrome.exe")));
        assert!(matches_browser_filter("edge", Some("msedge.exe")));
        assert!(!matches_browser_filter("chrome", Some("edge")));
    }

    #[test]
    fn test_parse_query_param_extracts_browser_name() {
        assert_eq!(
            parse_query_param("GET /events?browser=chrome HTTP/1.1", "browser"),
            Some("chrome".to_string())
        );
        assert_eq!(
            parse_query_param("GET /events?foo=1&browser=edge HTTP/1.1", "browser"),
            Some("edge".to_string())
        );
        assert_eq!(
            parse_query_param("GET /events HTTP/1.1", "browser"),
            None
        );
    }
}

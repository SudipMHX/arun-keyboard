//! Localhost loopback HTTP bridge enabling desktop browsers (`Edge`, `Chrome`, `Brave`, or
//! system default browser) to feed real Web Speech API (`SpeechRecognition`) transcripts into
//! ARUN's native Voice Typing pipeline.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use arun_voice::WEB_SPEECH_BRIDGE_WINDOW_TITLE;
use serde::Deserialize;

use crate::state::AppState;
use crate::voice_runtime::{record_voice_error_state, submit_voice_transcript};

const PREFERRED_BRIDGE_PORTS: std::ops::RangeInclusive<u16> = 47832..=47840;
const MAX_POST_BODY_BYTES: usize = 64 * 1024;
static SESSION_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Deserialize)]
struct BridgeEventPayload {
    kind: String,
    #[serde(default)]
    text: String,
}

/// Active loopback HTTP server handle for one Web Speech API dictation session.
pub struct WebSpeechBridgeHandle {
    addr: SocketAddr,
    token: String,
    active: Arc<AtomicBool>,
    client_connected: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for WebSpeechBridgeHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WebSpeechBridgeHandle")
            .field("addr", &self.addr)
            .field("active", &self.active.load(Ordering::Relaxed))
            .finish()
    }
}

impl WebSpeechBridgeHandle {
    /// Binds a loopback listener (`127.0.0.1`) and spawns `"arun-web-speech-bridge"`.
    pub fn start(state: Arc<AppState>, language: &str) -> Result<Self, String> {
        let listener = bind_loopback_listener()
            .map_err(|e| format!("failed to bind Web Speech loopback bridge: {e}"))?;
        let addr = listener
            .local_addr()
            .map_err(|e| format!("failed to inspect Web Speech bridge address: {e}"))?;
        let _ = listener.set_nonblocking(true);

        let token = generate_session_token();
        let active = Arc::new(AtomicBool::new(true));
        let client_connected = Arc::new(AtomicBool::new(false));
        let stop_ack = Arc::new(AtomicBool::new(false));
        let active_worker = Arc::clone(&active);
        let connected_worker = Arc::clone(&client_connected);
        let stop_ack_worker = Arc::clone(&stop_ack);
        let token_worker = token.clone();
        let lang_owned = sanitize_lang_tag(language);

        let join = thread::Builder::new()
            .name("arun-web-speech-bridge".into())
            .spawn(move || {
                run_bridge_server(
                    listener,
                    active_worker,
                    connected_worker,
                    stop_ack_worker,
                    state,
                    token_worker,
                    lang_owned,
                );
            })
            .map_err(|e| format!("failed to spawn Web Speech bridge thread: {e}"))?;

        Ok(Self {
            addr,
            token,
            active,
            client_connected,
            join: Some(join),
        })
    }

    /// Returns the localhost URL to open in the selected desktop browser.
    pub fn bridge_url(&self, language: &str) -> String {
        let lang = sanitize_lang_tag(language);
        format!(
            "http://127.0.0.1:{}/?token={}&lang={}",
            self.addr.port(),
            self.token,
            lang
        )
    }

    /// Signals the bridge to tell the browser to stop listening, waits briefly for `/api/poll`
    /// acknowledgement so the browser tab/window can auto-close, then stops the server thread.
    pub fn stop(&mut self) {
        self.active.store(false, Ordering::Release);
        if !self.client_connected.load(Ordering::Acquire) {
            let _ = TcpStream::connect_timeout(&self.addr, Duration::from_millis(60));
        }
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

impl Drop for WebSpeechBridgeHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

fn bind_loopback_listener() -> std::io::Result<TcpListener> {
    for port in PREFERRED_BRIDGE_PORTS {
        if let Ok(listener) = TcpListener::bind(("127.0.0.1", port)) {
            return Ok(listener);
        }
    }
    TcpListener::bind(("127.0.0.1", 0))
}

fn generate_session_token() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let seq = SESSION_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = u64::from(std::process::id());
    let mixed = nanos ^ seq.rotate_left(17) ^ pid.rotate_left(33);
    format!("{mixed:016x}{:08x}", seq ^ pid)
}

fn sanitize_lang_tag(lang: &str) -> String {
    let filtered: String = lang
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(16)
        .collect();
    if filtered.is_empty() {
        "bn-BD".into()
    } else {
        filtered
    }
}

fn run_bridge_server(
    listener: TcpListener,
    active: Arc<AtomicBool>,
    client_connected: Arc<AtomicBool>,
    stop_ack: Arc<AtomicBool>,
    state: Arc<AppState>,
    token: String,
    language: String,
) {
    let mut stop_deadline: Option<Instant> = None;

    loop {
        if !active.load(Ordering::Acquire) {
            if !client_connected.load(Ordering::Acquire) || stop_ack.load(Ordering::Acquire) {
                break;
            }
            let deadline =
                stop_deadline.get_or_insert_with(|| Instant::now() + Duration::from_millis(450));
            if Instant::now() >= *deadline {
                break;
            }
        }

        match listener.accept() {
            Ok((stream, _peer)) => {
                handle_http_connection(
                    stream,
                    &active,
                    &client_connected,
                    &stop_ack,
                    &state,
                    &token,
                    &language,
                );
            }
            Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(20));
            }
            Err(_) => {
                thread::sleep(Duration::from_millis(40));
            }
        }
    }
}

fn handle_http_connection(
    mut stream: TcpStream,
    active: &AtomicBool,
    client_connected: &AtomicBool,
    stop_ack: &AtomicBool,
    state: &Arc<AppState>,
    expected_token: &str,
    language: &str,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));

    let mut reader = BufReader::new(&stream);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).is_err() || request_line.is_empty() {
        return;
    }

    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("/");

    let mut content_length: usize = 0;
    let mut header_line = String::new();
    loop {
        header_line.clear();
        match reader.read_line(&mut header_line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                let trimmed = header_line.trim();
                if trimmed.is_empty() {
                    break;
                }
                if let Some((name, val)) = trimmed.split_once(':') {
                    if name.trim().eq_ignore_ascii_case("Content-Length") {
                        content_length = val.trim().parse::<usize>().unwrap_or(0);
                    }
                }
            }
        }
    }

    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let query_token = extract_query_param(query, "token").unwrap_or_default();
    if query_token != expected_token {
        write_http_response(
            &mut stream,
            "403 Forbidden",
            "text/plain; charset=utf-8",
            b"Invalid ARUN session token",
        );
        return;
    }

    match (method, path) {
        ("GET", "/") => {
            client_connected.store(true, Ordering::Release);
            let html = build_bridge_html(expected_token, language);
            write_http_response(
                &mut stream,
                "200 OK",
                "text/html; charset=utf-8",
                html.as_bytes(),
            );
        }
        ("GET", "/api/poll") => {
            client_connected.store(true, Ordering::Release);
            let is_active = active.load(Ordering::Acquire);
            let live_lang = sanitize_lang_tag(&state.voice_runtime.get_status().language);
            let json = format!(
                "{{\"active\":{},\"language\":\"{}\"}}",
                if is_active { "true" } else { "false" },
                live_lang
            );
            write_http_response(
                &mut stream,
                "200 OK",
                "application/json; charset=utf-8",
                json.as_bytes(),
            );
            if !is_active {
                stop_ack.store(true, Ordering::Release);
            }
        }
        ("POST", "/api/event") => {
            let len = content_length.min(MAX_POST_BODY_BYTES);
            let mut body = vec![0u8; len];
            if len > 0 && reader.read_exact(&mut body).is_err() {
                write_http_response(
                    &mut stream,
                    "400 Bad Request",
                    "application/json; charset=utf-8",
                    br#"{"ok":false}"#,
                );
                return;
            }
            match serde_json::from_slice::<BridgeEventPayload>(&body) {
                Ok(ev) => {
                    dispatch_browser_speech_event(state, ev, active, stop_ack);
                    write_http_response(
                        &mut stream,
                        "200 OK",
                        "application/json; charset=utf-8",
                        br#"{"ok":true}"#,
                    );
                }
                Err(_) => {
                    write_http_response(
                        &mut stream,
                        "400 Bad Request",
                        "application/json; charset=utf-8",
                        br#"{"ok":false}"#,
                    );
                }
            }
        }
        _ => {
            write_http_response(
                &mut stream,
                "404 Not Found",
                "text/plain; charset=utf-8",
                b"Not Found",
            );
        }
    }
}

fn dispatch_browser_speech_event(
    state: &Arc<AppState>,
    ev: BridgeEventPayload,
    active: &AtomicBool,
    stop_ack: &AtomicBool,
) {
    if ev.kind == "closed" {
        stop_ack.store(true, Ordering::Release);
        return;
    }
    if !active.load(Ordering::Acquire) {
        return;
    }
    match ev.kind.as_str() {
        "listening" => {
            state.voice_runtime.on_web_speech_listening();
        }
        "permission-needed" => {
            state.voice_runtime.on_web_speech_permission_needed();
        }
        "interim" => {
            let _ = submit_voice_transcript(state, ev.text, false);
        }
        "final" => {
            if !ev.text.trim().is_empty() {
                let _ = submit_voice_transcript(state, ev.text, true);
            }
        }
        "error" => {
            let msg = if ev.text.trim().is_empty() {
                "Browser Web Speech recognition reported an error.".to_owned()
            } else {
                ev.text
            };
            let _ = record_voice_error_state(state, msg);
        }
        _ => {}
    }
}

fn extract_query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key {
                return Some(v.to_owned());
            }
        }
    }
    None
}

fn write_http_response(stream: &mut TcpStream, status: &str, content_type: &str, body: &[u8]) {
    let headers = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(headers.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn build_bridge_html(token: &str, language: &str) -> String {
    let title = WEB_SPEECH_BRIDGE_WINDOW_TITLE;
    format!(
        r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>{title}</title>
  <style>
    :root {{ color-scheme: dark; }}
    body {{
      margin: 0;
      min-height: 100vh;
      font-family: "Segoe UI", system-ui, sans-serif;
      background: linear-gradient(145deg, #0b1322 0%, #162238 100%);
      color: #f8fafc;
      display: flex;
      align-items: center;
      justify-content: center;
      padding: 10px;
      box-sizing: border-box;
    }}
    .card {{
      width: 100%;
      max-width: 300px;
      background: rgba(255,255,255,0.06);
      border: 1px solid rgba(255,255,255,0.16);
      border-radius: 14px;
      padding: 12px;
      box-shadow: 0 14px 32px rgba(0,0,0,0.45);
    }}
    .row {{ display:flex; align-items:center; justify-content:space-between; gap:10px; }}
    .title {{ font-size: 16px; font-weight: 700; }}
    .pill {{
      font-size: 11px;
      font-weight: 700;
      padding: 4px 10px;
      border-radius: 999px;
      background: rgba(14,165,233,0.2);
      border: 1px solid rgba(56,189,248,0.45);
      color: #7dd3fc;
    }}
    .hint {{ font-size: 12px; color: #cbd5e1; margin-top: 8px; line-height: 1.45; }}
    .box {{
      margin-top: 12px;
      min-height: 64px;
      background: rgba(15,23,42,0.55);
      border: 1px solid rgba(255,255,255,0.1);
      border-radius: 10px;
      padding: 10px 12px;
      font-size: 14px;
      color: #e2e8f0;
      word-break: break-word;
    }}
    .btn {{
      margin-top: 12px;
      width: 100%;
      padding: 10px 12px;
      border-radius: 10px;
      border: 1px solid rgba(56,189,248,0.45);
      background: #0ea5e9;
      color: #fff;
      font-weight: 700;
      font-size: 13px;
      cursor: pointer;
    }}
  </style>
</head>
<body>
  <div class="card">
    <div class="row">
      <div class="title">অরুণ · Arun Voice Bridge</div>
      <div id="status" class="pill">Starting…</div>
    </div>
    <div class="hint">
      Keep this compact bridge window open (you can minimize or Alt+Tab to Notepad/any app).
      Speech recognized in <strong id="langLabel">{language}</strong> types directly into your active window.
    </div>
    <div id="preview" class="box">Waiting for speech…</div>
    <button id="micBtn" class="btn" type="button">Start / Restart Microphone</button>
  </div>
  <script>
    const TOKEN = {token:?};
    let LANG = {language:?};
    const statusEl = document.getElementById("status");
    const langBannerEl = document.getElementById("langLabel");
    const previewEl = document.getElementById("preview");
    const micBtn = document.getElementById("micBtn");
    const SpeechRec = window.SpeechRecognition || window.webkitSpeechRecognition;

    let active = true;
    let rec = null;
    let nextFinalIndex = 0;
    const committedFinals = new Map();

    async function postEvent(kind, text) {{
      try {{
        await fetch("/api/event?token=" + encodeURIComponent(TOKEN), {{
          method: "POST",
          headers: {{ "Content-Type": "application/json" }},
          body: JSON.stringify({{ kind, text: text || "" }})
        }});
      }} catch (_) {{}}
    }}

    function stopAndResetRecognition() {{
      nextFinalIndex = 0;
      committedFinals.clear();
      previewEl.textContent = "Waiting for speech...";
      if (rec) {{
        const r = rec;
        rec = null;
        r.onstart = r.onresult = r.onerror = r.onend = null;
        try {{ r.abort(); }} catch (_) {{}}
        try {{ r.stop(); }} catch (_) {{}}
      }}
    }}

    window.addEventListener("pagehide", stopAndResetRecognition);
    window.addEventListener("beforeunload", stopAndResetRecognition);

    function startRecognition() {{
      if (!active) return;
      if (!SpeechRec) {{
        statusEl.textContent = "Unsupported";
        previewEl.textContent = "This browser does not support Web Speech API (SpeechRecognition). Try Edge, Chrome, or Local Whisper.";
        postEvent("error", "Selected browser does not expose SpeechRecognition API.");
        return;
      }}
      stopAndResetRecognition();
      rec = new SpeechRec();
      rec.lang = LANG;
      rec.continuous = true;
      rec.interimResults = true;

      rec.onstart = () => {{
        nextFinalIndex = 0;
        committedFinals.clear();
        statusEl.textContent = "Listening (" + LANG + ")";
        postEvent("listening", LANG);
      }};

      rec.onresult = (event) => {{
        if (!active) return;
        let interim = "";
        let typedFinal = false;
        const startIdx = Math.min(event.resultIndex || 0, nextFinalIndex);
        for (let i = startIdx; i < event.results.length; i++) {{
          const res = event.results[i];
          const raw = res[0] ? String(res[0].transcript || "") : "";
          if (res.isFinal) {{
            let delta = "";
            if (i >= nextFinalIndex) {{
              delta = raw.trim();
              nextFinalIndex = i + 1;
              committedFinals.set(i, raw);
            }} else {{
              const prev = committedFinals.get(i) || "";
              if (raw.length > prev.length && raw.startsWith(prev)) {{
                delta = raw.slice(prev.length).trim();
                committedFinals.set(i, raw);
              }}
            }}
            if (delta) {{
              typedFinal = true;
              postEvent("final", delta);
            }}
          }} else if (i >= nextFinalIndex) {{
            interim += raw;
          }}
        }}
        const trimmedInterim = interim.trim();
        if (trimmedInterim) {{
          previewEl.textContent = trimmedInterim;
          postEvent("interim", trimmedInterim);
        }} else if (typedFinal) {{
          previewEl.textContent = "Waiting for speech...";
          postEvent("interim", "");
        }}
      }};

      rec.onerror = (ev) => {{
        const err = ev && ev.error ? ev.error : "unknown";
        if (err === "no-speech" || err === "aborted") {{
          return;
        }}
        statusEl.textContent = "Error: " + err;
        if (err === "not-allowed" || err === "service-not-allowed") {{
          previewEl.textContent = "Click 'Start / Restart Microphone' and allow microphone permission for 127.0.0.1.";
          postEvent("permission-needed", err);
        }} else if (err === "network") {{
          postEvent("error", "Browser Web Speech API reported a network/service error.");
        }}
      }};

      rec.onend = () => {{
        if (active && rec) {{
          setTimeout(() => {{
            if (active && rec) {{
              try {{ rec.start(); }} catch (_) {{}}
            }}
          }}, 180);
        }}
      }};

      try {{
        rec.start();
      }} catch (e) {{
        statusEl.textContent = "Click Button";
        previewEl.textContent = "Click 'Start / Restart Microphone' to start listening.";
      }}
    }}

    try {{ window.resizeTo(320, 200); }} catch (_) {{}}
    micBtn.addEventListener("click", () => startRecognition());

    function closeBridgeTab() {{
      active = false;
      clearInterval(pollTimer);
      statusEl.textContent = "Stopped";
      stopAndResetRecognition();
      try {{
        fetch("/api/event?token=" + encodeURIComponent(TOKEN), {{
          method: "POST",
          headers: {{ "Content-Type": "application/json" }},
          body: JSON.stringify({{ kind: "closed", text: "" }}),
          keepalive: true
        }}).catch(() => {{}});
      }} catch (_) {{}}
      try {{ window.close(); }} catch (_) {{}}
    }}

    let pollFailures = 0;
    const pollTimer = setInterval(async () => {{
      try {{
        const r = await fetch("/api/poll?token=" + encodeURIComponent(TOKEN));
        const data = await r.json();
        pollFailures = 0;
        if (!data.active) {{
          closeBridgeTab();
          return;
        }}
        if (data.language && data.language !== LANG) {{
          LANG = data.language;
          if (langBannerEl) langBannerEl.textContent = LANG;
          startRecognition();
        }}
      }} catch (_) {{
        pollFailures += 1;
        if (pollFailures >= 2) {{
          closeBridgeTab();
        }}
      }}
    }}, 150);

    startRecognition();
  </script>
</body>
</html>"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::AtomicU64;

    static BRIDGE_TEST_SEQ: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(label: &str) -> PathBuf {
        let seq = BRIDGE_TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "arun_ws_bridge_test_{label}_{}_{seq}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn sanitize_lang_tag_preserves_bcp47_and_blocks_injection() {
        assert_eq!(sanitize_lang_tag("bn-BD"), "bn-BD");
        assert_eq!(sanitize_lang_tag("en-US\"<script>"), "en-USscript");
        assert_eq!(sanitize_lang_tag("   "), "bn-BD");
    }

    #[test]
    fn web_speech_bridge_serves_html_enforces_token_and_ingests_final_transcript() {
        let dir = temp_dir("loopback");
        let state = Arc::new(AppState::initialize(dir.join("config.json"), None).unwrap());
        let mut bridge = WebSpeechBridgeHandle::start(Arc::clone(&state), "bn-BD").unwrap();
        let port = bridge.addr.port();
        let token = bridge.token.clone();

        // 1. Wrong token returns 403
        let mut bad_sock = TcpStream::connect(("127.0.0.1", port)).unwrap();
        bad_sock
            .write_all(b"GET /?token=wrong HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
            .unwrap();
        let mut bad_resp = String::new();
        let _ = bad_sock.read_to_string(&mut bad_resp);
        assert!(bad_resp.contains("403 Forbidden"));

        // 2. Valid token GET / serves SpeechRecognition HTML
        let mut html_sock = TcpStream::connect(("127.0.0.1", port)).unwrap();
        html_sock
            .write_all(
                format!("GET /?token={token}&lang=bn-BD HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
                    .as_bytes(),
            )
            .unwrap();
        let mut html_resp = String::new();
        let _ = html_sock.read_to_string(&mut html_resp);
        assert!(html_resp.contains("200 OK"));
        assert!(html_resp.contains("webkitSpeechRecognition"));
        assert!(html_resp.contains("stopAndResetRecognition"));
        assert!(html_resp.contains("r.abort()"));
        assert!(html_resp.contains("committedFinals"));
        assert!(html_resp.contains(r#"kind: "closed""#));

        // 3. POST /api/event ingests final Bangla transcript + punctuation
        let body = r#"{"kind":"final","text":"আমি বাংলায় গান গাই দাঁড়ি"}"#;
        let req = format!(
            "POST /api/event?token={token} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            body.len(),
            body
        );
        let mut post_sock = TcpStream::connect(("127.0.0.1", port)).unwrap();
        post_sock.write_all(req.as_bytes()).unwrap();
        let mut post_resp = String::new();
        let _ = post_sock.read_to_string(&mut post_resp);
        assert!(post_resp.contains("200 OK"));
        assert_eq!(
            state.voice_runtime.get_status().final_text,
            "আমি বাংলা\u{09df} গান গাই।"
        );

        // 4. Stopping the bridge rejects late transcript events, delivers `active:false`, and acks `"closed"`
        let stopper = std::thread::spawn(move || {
            bridge.stop();
        });
        std::thread::sleep(Duration::from_millis(60));

        let late_body = r#"{"kind":"final","text":"দেরিতে আসা কথা"}"#;
        let late_req = format!(
            "POST /api/event?token={token} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            late_body.len(),
            late_body
        );
        if let Ok(mut late_sock) = TcpStream::connect(("127.0.0.1", port)) {
            let _ = late_sock.write_all(late_req.as_bytes());
            let mut late_resp = String::new();
            let _ = late_sock.read_to_string(&mut late_resp);
        }
        assert_eq!(
            state.voice_runtime.get_status().final_text,
            "আমি বাংলা\u{09df} গান গাই।"
        );

        let mut poll_sock = TcpStream::connect(("127.0.0.1", port)).unwrap();
        poll_sock
            .write_all(
                format!("GET /api/poll?token={token} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
                    .as_bytes(),
            )
            .unwrap();
        let mut poll_resp = String::new();
        let _ = poll_sock.read_to_string(&mut poll_resp);
        assert!(poll_resp.contains(r#""active":false"#));

        let closed_body = r#"{"kind":"closed","text":""}"#;
        let closed_req = format!(
            "POST /api/event?token={token} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            closed_body.len(),
            closed_body
        );
        if let Ok(mut closed_sock) = TcpStream::connect(("127.0.0.1", port)) {
            let _ = closed_sock.write_all(closed_req.as_bytes());
            let mut closed_resp = String::new();
            let _ = closed_sock.read_to_string(&mut closed_resp);
        }
        stopper.join().unwrap();

        let _ = std::fs::remove_dir_all(&dir);
    }
}

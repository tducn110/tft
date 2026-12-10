//! Localhost ingest endpoint for the Overwolf GEP bridge plugin.
//!
//! The companion plugin (`workers/overwolf-tft-bridge`) POSTs merged GEP feature
//! maps to `http://127.0.0.1:<GEP_INGEST_PORT>/`. This module is a tiny blocking
//! HTTP/1.1 listener — one connection at a time is fine for a single localhost
//! client posting every ~1.5s.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tft_core::{GepSnapshot, GEP_INGEST_PORT};

const MAX_BODY_BYTES: usize = 2 * 1024 * 1024;
const IO_TIMEOUT: Duration = Duration::from_secs(5);

/// Bind and spawn the accept loop. Returns `Err` when the port is already taken —
/// the caller logs and continues without GEP rather than crashing the app.
pub(crate) fn spawn_gep_server(snapshot: Arc<Mutex<GepSnapshot>>) -> std::io::Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", GEP_INGEST_PORT))?;
    listener.set_nonblocking(false)?;
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            match stream {
                Ok(mut stream) => handle_connection(&mut stream, &snapshot),
                Err(err) => {
                    crate::window_manager::log_window_error("gep_accept", err);
                    break;
                }
            }
        }
    });
    Ok(())
}

fn handle_connection(stream: &mut TcpStream, snapshot: &Arc<Mutex<GepSnapshot>>) {
    let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
    let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
    let Some((method, body)) = read_request(stream) else {
        return;
    };
    match (method.as_str(), body) {
        ("POST", Some(body)) => match serde_json::from_str::<serde_json::Value>(&body) {
            Ok(value) => {
                snapshot
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .apply_post_body(&value);
                respond(stream, 200, "{\"ok\":true}");
            }
            Err(_) => respond(stream, 400, "{\"ok\":false,\"error\":\"invalid json\"}"),
        },
        ("GET", _) => respond(stream, 200, "{\"ok\":true,\"service\":\"gep-ingest\"}"),
        _ => respond(stream, 404, "{\"ok\":false}"),
    }
}

/// Read request line + headers + Content-Length body. Returns (METHOD, body).
fn read_request(stream: &mut TcpStream) -> Option<(String, Option<String>)> {
    let mut buf = Vec::with_capacity(8192);
    let mut chunk = [0u8; 8192];
    let header_end = loop {
        if let Some(pos) = find_subslice(&buf, b"\r\n\r\n") {
            break pos + 4;
        }
        if buf.len() > MAX_BODY_BYTES {
            return None;
        }
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&chunk[..n]);
    };

    let head = String::from_utf8_lossy(&buf[..header_end]).to_string();
    let mut lines = head.lines();
    let request_line = lines.next()?;
    let method = request_line.split_whitespace().next()?.to_string();
    let content_length = lines
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.trim()
                .eq_ignore_ascii_case("content-length")
                .then(|| value.trim().parse::<usize>().ok())
                .flatten()
        })
        .unwrap_or(0)
        .min(MAX_BODY_BYTES);

    let mut body = buf[header_end..].to_vec();
    while body.len() < content_length {
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..n]);
        if body.len() > MAX_BODY_BYTES {
            body.truncate(MAX_BODY_BYTES);
            break;
        }
    }
    body.truncate(content_length);
    Some((
        method,
        (!body.is_empty()).then(|| String::from_utf8_lossy(&body).to_string()),
    ))
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn respond(stream: &mut TcpStream, status: u16, body: &str) {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        _ => "Error",
    };
    let response = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes());
}

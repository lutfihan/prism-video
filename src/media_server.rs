use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

/// Lightweight localhost-only HTTP/1.1 Range streaming server so WebView2's
/// native <video> element can play and scrub arbitrarily large local video files
/// with zero RAM bloat and full hardware decoding.
pub struct MediaServer {
    port: u16,
    token: String,
    registry: Arc<RwLock<HashMap<String, PathBuf>>>,
}

impl MediaServer {
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0")
            .expect("Yerel medya sunucusu başlatılamadı");
        let port = listener.local_addr().unwrap().port();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(42);
        let token = format!("{:x}", nanos ^ (std::process::id() as u128 * 0x9E37_79B9));
        let registry: Arc<RwLock<HashMap<String, PathBuf>>> =
            Arc::new(RwLock::new(HashMap::new()));

        let reg_clone = Arc::clone(&registry);
        let tok_clone = token.clone();

        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let reg = Arc::clone(&reg_clone);
                let tok = tok_clone.clone();
                std::thread::spawn(move || {
                    handle_connection(stream, &reg, &tok);
                });
            }
        });

        Self {
            port,
            token,
            registry,
        }
    }

    /// Registers a file under `key` (e.g. "v1" or "v1_out") and returns its stream URL.
    pub fn register(&self, key: &str, path: PathBuf) -> String {
        if let Ok(mut map) = self.registry.write() {
            map.insert(key.to_string(), path);
        }
        format!("http://127.0.0.1:{}/media/{}/{}", self.port, self.token, key)
    }

    pub fn unregister_prefix(&self, id: &str) {
        if let Ok(mut map) = self.registry.write() {
            map.remove(id);
            map.remove(&format!("{id}_out"));
        }
    }

    pub fn clear(&self) {
        if let Ok(mut map) = self.registry.write() {
            map.clear();
        }
    }
}

fn mime_for_path(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_lowercase())
        .as_deref()
    {
        Some("mp4" | "m4v") => "video/mp4",
        Some("webm") => "video/webm",
        Some("mov") => "video/quicktime",
        Some("mkv") => "video/x-matroska",
        Some("ogv") => "video/ogg",
        Some("avi") => "video/x-msvideo",
        Some("ts" | "mts" | "m2ts") => "video/mp2t",
        _ => "application/octet-stream",
    }
}

fn parse_range(header: &str, file_len: u64) -> Option<(u64, u64)> {
    let spec = header.trim().strip_prefix("bytes=")?;
    let first = spec.split(',').next()?.trim();
    let (start_s, end_s) = first.split_once('-')?;

    if start_s.is_empty() {
        // Suffix range: bytes=-500
        let suffix: u64 = end_s.parse().ok()?;
        if suffix == 0 || file_len == 0 {
            return None;
        }
        let start = file_len.saturating_sub(suffix);
        return Some((start, file_len - 1));
    }

    let start: u64 = start_s.parse().ok()?;
    if start >= file_len {
        return None;
    }
    let end = if end_s.is_empty() {
        file_len - 1
    } else {
        end_s.parse::<u64>().ok()?.min(file_len - 1)
    };
    if end < start {
        return None;
    }
    Some((start, end))
}

fn write_simple(stream: &mut TcpStream, status: &str) {
    let resp = format!(
        "HTTP/1.1 {status}\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    );
    let _ = stream.write_all(resp.as_bytes());
}

fn handle_connection(
    mut stream: TcpStream,
    registry: &Arc<RwLock<HashMap<String, PathBuf>>>,
    expected_token: &str,
) {
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(5)));

    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });

    let mut request_line = String::new();
    if reader.read_line(&mut request_line).unwrap_or(0) == 0 {
        return;
    }

    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let raw_target = parts.next().unwrap_or("");

    let mut range_header: Option<String> = None;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((name, value)) = trimmed.split_once(':') {
            if name.eq_ignore_ascii_case("range") {
                range_header = Some(value.trim().to_string());
            }
        }
    }

    if method == "OPTIONS" {
        let resp = "HTTP/1.1 204 No Content\r\n\
            Access-Control-Allow-Origin: *\r\n\
            Access-Control-Allow-Methods: GET, HEAD, OPTIONS\r\n\
            Access-Control-Allow-Headers: Range\r\n\
            Connection: close\r\n\r\n";
        let _ = stream.write_all(resp.as_bytes());
        return;
    }

    if method != "GET" && method != "HEAD" {
        write_simple(&mut stream, "405 Method Not Allowed");
        return;
    }

    // Strip optional query string (cache-buster)
    let path_only = raw_target.split('?').next().unwrap_or("");
    let segments: Vec<&str> = path_only.trim_start_matches('/').split('/').collect();
    if segments.len() != 3 || segments[0] != "media" || segments[1] != expected_token {
        write_simple(&mut stream, "404 Not Found");
        return;
    }

    let key = segments[2];
    let file_path = match registry.read().ok().and_then(|m| m.get(key).cloned()) {
        Some(p) => p,
        None => {
            write_simple(&mut stream, "404 Not Found");
            return;
        }
    };

    let mut file = match File::open(&file_path) {
        Ok(f) => f,
        Err(_) => {
            write_simple(&mut stream, "404 Not Found");
            return;
        }
    };

    let file_len = match file.metadata() {
        Ok(m) => m.len(),
        Err(_) => {
            write_simple(&mut stream, "500 Internal Server Error");
            return;
        }
    };

    let mime = mime_for_path(&file_path);

    let (status_line, start, end, content_range_hdr) = if let Some(rh) = range_header.as_deref() {
        match parse_range(rh, file_len) {
            Some((s, e)) => (
                "HTTP/1.1 206 Partial Content",
                s,
                e,
                Some(format!("Content-Range: bytes {s}-{e}/{file_len}\r\n")),
            ),
            None => {
                let resp = format!(
                    "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{file_len}\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n"
                );
                let _ = stream.write_all(resp.as_bytes());
                return;
            }
        }
    } else {
        (
            "HTTP/1.1 200 OK",
            0,
            file_len.saturating_sub(1),
            None,
        )
    };

    let content_len = if file_len == 0 { 0 } else { end - start + 1 };

    let mut headers = format!(
        "{status_line}\r\n\
        Content-Type: {mime}\r\n\
        Content-Length: {content_len}\r\n\
        Accept-Ranges: bytes\r\n\
        Access-Control-Allow-Origin: *\r\n\
        Cache-Control: no-store\r\n\
        Connection: close\r\n"
    );
    if let Some(cr) = content_range_hdr {
        headers.push_str(&cr);
    }
    headers.push_str("\r\n");

    if stream.write_all(headers.as_bytes()).is_err() {
        return;
    }
    if method == "HEAD" || content_len == 0 {
        return;
    }

    if file.seek(SeekFrom::Start(start)).is_err() {
        return;
    }

    let mut remaining = content_len;
    let mut buf = [0u8; 64 * 1024];
    while remaining > 0 {
        let to_read = (remaining as usize).min(buf.len());
        match file.read(&mut buf[..to_read]) {
            Ok(0) => break,
            Ok(n) => {
                if stream.write_all(&buf[..n]).is_err() {
                    break;
                }
                remaining -= n as u64;
            }
            Err(_) => break,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_http_range_streaming() {
        let server = MediaServer::start();
        let tmp = std::env::temp_dir().join("prism_range_test.mp4");
        let payload = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";
        std::fs::write(&tmp, payload).unwrap();

        let url = server.register("clip1", tmp.clone());
        let without_http = url.strip_prefix("http://").unwrap();
        let (addr, path) = without_http.split_once('/').unwrap();

        let mut conn = TcpStream::connect(addr).unwrap();
        let req = format!(
            "GET /{path} HTTP/1.1\r\nHost: {addr}\r\nRange: bytes=10-19\r\nConnection: close\r\n\r\n"
        );
        conn.write_all(req.as_bytes()).unwrap();

        let mut resp = Vec::new();
        conn.read_to_end(&mut resp).unwrap();
        let text = String::from_utf8_lossy(&resp);
        assert!(text.starts_with("HTTP/1.1 206 Partial Content"), "Got: {text}");
        assert!(text.contains("Content-Range: bytes 10-19/36"));
        assert!(text.ends_with("ABCDEFGHIJ"));

        let _ = std::fs::remove_file(&tmp);
    }
}

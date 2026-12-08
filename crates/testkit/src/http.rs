//! Just enough HTTP/1.1 to stand in for a provider: read one request, write one response.

use std::collections::HashMap;
use std::io;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// The most a fake will buffer for one request's head.
const MAX_HEAD: usize = 64 * 1024;

/// One request as the fake received it.
pub struct Incoming {
    pub method: String,
    pub path: String,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
}

/// Reads one request. `None` when the client connected and left without sending one.
pub async fn read_request(stream: &mut TcpStream) -> io::Result<Option<Incoming>> {
    let mut buffer = Vec::new();
    let head_end = loop {
        if let Some(end) = buffer.windows(4).position(|w| w == b"\r\n\r\n") {
            break end;
        }
        if buffer.len() > MAX_HEAD {
            return Err(io::Error::other("request head too large"));
        }
        let mut chunk = [0_u8; 4096];
        let read = stream.read(&mut chunk).await?;
        if read == 0 {
            return Ok(None);
        }
        buffer.extend_from_slice(chunk.get(..read).unwrap_or_default());
    };
    let head = String::from_utf8_lossy(buffer.get(..head_end).unwrap_or_default()).into_owned();
    let mut lines = head.lines();
    let mut start = lines.next().unwrap_or_default().split_whitespace();
    let method = start.next().unwrap_or_default().to_owned();
    let path = start.next().unwrap_or_default().to_owned();
    let headers: HashMap<String, String> = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.trim().to_ascii_lowercase(), value.trim().to_owned()))
        .collect();
    let length: usize = headers.get("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut body = buffer.get(head_end + 4..).unwrap_or_default().to_vec();
    while body.len() < length {
        let mut chunk = [0_u8; 4096];
        let read = stream.read(&mut chunk).await?;
        if read == 0 {
            break;
        }
        body.extend_from_slice(chunk.get(..read).unwrap_or_default());
    }
    Ok(Some(Incoming { method, path, headers, body }))
}

/// Writes a complete response with a body of known length.
pub async fn respond(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    body: &str,
) -> io::Result<()> {
    let headers = [("content-type".to_owned(), content_type.to_owned())];
    respond_with(stream, status, &headers, body.as_bytes()).await
}

/// Writes a complete response with these headers and a body of known length.
pub async fn respond_with(
    stream: &mut TcpStream,
    status: u16,
    headers: &[(String, String)],
    body: &[u8],
) -> io::Result<()> {
    let length = [("content-length".to_owned(), body.len().to_string())];
    write_head(stream, status, &[headers, &length].concat()).await?;
    stream.write_all(body).await?;
    stream.shutdown().await
}

/// Starts a streamed response whose body ends when the connection closes.
pub async fn start_stream(stream: &mut TcpStream) -> io::Result<()> {
    let headers = [("content-type".to_owned(), "text/event-stream".to_owned())];
    write_head(stream, 200, &headers).await?;
    stream.flush().await
}

/// Waits until the client hangs up on a response it's still waiting on. The client sends
/// nothing more on that connection, so a read ends only when it hangs up.
pub async fn until_hang_up(stream: &mut TcpStream) {
    let mut byte = [0_u8; 1];
    let _ = stream.read(&mut byte).await;
}

/// Writes a response's status line and headers, saying the connection closes after it.
pub async fn write_head(
    stream: &mut TcpStream,
    status: u16,
    headers: &[(String, String)],
) -> io::Result<()> {
    let lines: String = headers
        .iter()
        .flat_map(|(name, value)| [name.as_str(), ": ", value.as_str(), "\r\n"])
        .collect();
    let head = format!("HTTP/1.1 {status} Fake\r\n{lines}connection: close\r\n\r\n");
    stream.write_all(head.as_bytes()).await
}

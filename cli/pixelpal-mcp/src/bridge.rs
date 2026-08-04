//! Talking to the running overlay over the event bus.
//!
//! Same socket as `pixelpal-emit` (HANDOFF §2: hooks, MCP and the menu bar all
//! poke the same state machine through one append-only stream). Unlike the hook
//! shim, MCP calls need answers, so this side can also read a reply back on the
//! same connection.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

use serde_json::{json, Value};

const SOCKET_PATH: &str = "/tmp/pixelpal.sock";
/// The overlay answers immediately or not at all; a wedged app must not hang
/// Claude's tool call.
const TIMEOUT: Duration = Duration::from_millis(500);

fn connect() -> Result<UnixStream, String> {
    let stream = UnixStream::connect(SOCKET_PATH)
        .map_err(|_| "PixelPal is not running — start the app and try again.".to_string())?;
    let _ = stream.set_read_timeout(Some(TIMEOUT));
    let _ = stream.set_write_timeout(Some(TIMEOUT));
    Ok(stream)
}

fn write_line(stream: &mut UnixStream, value: &Value) -> Result<(), String> {
    let mut line = value.to_string();
    line.push('\n');
    stream
        .write_all(line.as_bytes())
        .map_err(|err| format!("could not reach PixelPal: {err}"))?;
    stream.flush().map_err(|err| format!("could not reach PixelPal: {err}"))
}

/// Fire-and-forget: tells the companion to do something.
pub fn send(tool: &str, args: &Value) -> Result<(), String> {
    let mut stream = connect()?;
    write_line(&mut stream, &json!({ "event": "mcp", "tool": tool, "args": args }))
}

/// Request/response: asks the companion something and waits for one line back.
pub fn query(what: &str) -> Result<Value, String> {
    let mut stream = connect()?;
    write_line(&mut stream, &json!({ "query": what }))?;

    let mut reply = String::new();
    BufReader::new(&stream)
        .read_line(&mut reply)
        .map_err(|err| format!("PixelPal did not answer: {err}"))?;
    if reply.trim().is_empty() {
        return Err("PixelPal did not answer.".to_string());
    }
    serde_json::from_str(reply.trim())
        .map_err(|err| format!("PixelPal sent something unreadable: {err}"))
}

//! `pixelpal-emit` — the hook shim.
//!
//! Claude Code runs this on every hook, so its entire job is: write one JSON
//! line to PixelPal's unix socket and get out of the way. Design rules, in
//! priority order:
//!
//! 1. **Never break a Claude session.** If PixelPal isn't running, the socket is
//!    missing, or anything at all goes wrong, exit 0 in silence. A desktop pet
//!    is never worth failing a hook over.
//! 2. **Never block.** Connect and write under short timeouts; a hung reader
//!    must not stall the user's terminal.
//! 3. **Stay tiny.** std + serde_json, no async runtime, no Tauri.
//!
//! Usage:
//!   pixelpal-emit <event> [--tool <name>] [--message <text>]
//!
//! On `tool_end`, hook JSON arriving on stdin is inspected for a failed tool
//! result; if found, the event is upgraded to `error` so the pet can freak out
//! (HANDOFF §3a, "error result detected").

use std::io::{IsTerminal, Read, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

/// The one event bus. Shared with the app; keep in sync with `bus.rs`.
const SOCKET_PATH: &str = "/tmp/pixelpal.sock";

/// Generous enough for a local socket, short enough to never be noticed.
const CONNECT_TIMEOUT: Duration = Duration::from_millis(50);
const WRITE_TIMEOUT: Duration = Duration::from_millis(50);

/// Hook payloads are small; cap the read so a pathological tool result cannot
/// make the shim expensive.
const MAX_STDIN: u64 = 256 * 1024;

const EVENT_TOOL_END: &str = "tool_end";
const EVENT_ERROR: &str = "error";
const EVENT_TOOL_START: &str = "tool_start";
const EVENT_PROMPT: &str = "prompt";

/// Easter eggs that need to see *what* Claude is doing, not just that it did
/// something (HANDOFF §8). Both read the same hook payload the error check
/// already reads, so neither costs an extra syscall.
///
/// `rm -rf` in a tool call makes the pet faint; a prompt containing "please"
/// earns a nod. Nothing about either is stored or sent anywhere — the payload
/// is inspected in-process and dropped.
const DANGER_NEEDLE: &str = "rm -rf";
const POLITE_NEEDLE: &str = "please";

fn main() {
    // Every path below is infallible-by-design: emit() swallows its own errors.
    let mut args = std::env::args().skip(1);
    let Some(event) = args.next() else { return };

    let mut tool = None;
    let mut message = None;
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--tool" => tool = args.next(),
            "--message" => message = args.next(),
            _ => {}
        }
    }

    // The payload can only be read once, so every check that needs it shares
    // one read.
    let payload = read_payload(&event);
    let mut flags = Vec::new();

    let event = if event == EVENT_TOOL_END && reports_error(payload.as_ref()) {
        EVENT_ERROR.to_string()
    } else {
        event
    };

    if event == EVENT_TOOL_START && mentions(payload.as_ref(), "tool_input", DANGER_NEEDLE) {
        flags.push("danger");
    }
    if event == EVENT_PROMPT && mentions(payload.as_ref(), "prompt", POLITE_NEEDLE) {
        flags.push("polite");
    }

    emit(&event, tool.as_deref(), message.as_deref(), &flags);
}

/// Reads the hook's stdin payload (if any) and reports whether the tool failed.
///
/// Claude Code hands PostToolUse hooks a JSON object containing `tool_response`.
/// Only explicit failure flags count — inferring failure from stderr would make
/// the pet panic over harmless warnings.
fn read_payload(event: &str) -> Option<serde_json::Value> {
    // Only the events that actually inspect it pay for the read.
    if !matches!(event, EVENT_TOOL_END | EVENT_TOOL_START | EVENT_PROMPT) {
        return None;
    }
    // Run by hand from a terminal there is no payload, and reading would block
    // until the user pressed Ctrl-D. Hooks always pipe their JSON in.
    if std::io::stdin().is_terminal() {
        return None;
    }

    let mut raw = String::new();
    if std::io::stdin()
        .take(MAX_STDIN)
        .read_to_string(&mut raw)
        .is_err()
        || raw.is_empty()
    {
        return None;
    }
    serde_json::from_str(&raw).ok()
}

fn reports_error(payload: Option<&serde_json::Value>) -> bool {
    let Some(payload) = payload else { return false };
    let response = &payload["tool_response"];
    response["is_error"].as_bool() == Some(true) || response["success"].as_bool() == Some(false)
}

/// Whether `field` of the payload mentions `needle`, case-insensitively.
///
/// The field is serialised back to text rather than walked, because a tool
/// input is an arbitrarily shaped object and the command could be nested
/// anywhere inside it.
fn mentions(payload: Option<&serde_json::Value>, field: &str, needle: &str) -> bool {
    let Some(payload) = payload else { return false };
    let value = &payload[field];
    if value.is_null() {
        return false;
    }
    let text = match value.as_str() {
        Some(text) => text.to_lowercase(),
        None => value.to_string().to_lowercase(),
    };
    text.contains(needle)
}

/// Writes one JSON line to the bus. Silent on every failure, by design.
fn emit(event: &str, tool: Option<&str>, message: Option<&str>, flags: &[&str]) {
    let mut line = serde_json::Map::new();
    line.insert("event".into(), serde_json::Value::String(event.to_string()));
    if let Some(tool) = tool {
        line.insert("tool".into(), serde_json::Value::String(tool.to_string()));
    }
    if let Some(message) = message {
        line.insert("message".into(), serde_json::Value::String(message.to_string()));
    }
    for flag in flags {
        line.insert((*flag).into(), serde_json::Value::Bool(true));
    }
    let Ok(mut body) = serde_json::to_string(&serde_json::Value::Object(line)) else {
        return;
    };
    body.push('\n');

    // UnixStream has no connect_timeout; the connect itself is a local, instant
    // operation, and a missing socket fails immediately rather than hanging.
    let Ok(mut stream) = UnixStream::connect(SOCKET_PATH) else { return };
    let _ = stream.set_write_timeout(Some(WRITE_TIMEOUT));
    let _ = stream.set_read_timeout(Some(CONNECT_TIMEOUT));
    let _ = stream.write_all(body.as_bytes());
    let _ = stream.flush();
}

//! The event bus: one unix socket, JSON lines.
//!
//! Hooks, the MCP server (M4) and the tray all need to poke the same state
//! machine. A single append-only event stream keeps ordering sane and makes the
//! whole app debuggable from a terminal:
//!
//! ```sh
//! echo '{"event":"prompt"}' | nc -U /tmp/pixelpal.sock
//! ```
//!
//! Everything arriving here is forwarded to the overlay's WebView, which owns
//! the mode machine.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};

use crate::status::Status;
use crate::tray;

/// Shared with `pixelpal-emit`; keep the two in sync.
pub const SOCKET_PATH: &str = "/tmp/pixelpal.sock";

/// The event the WebView listens for.
pub const EVENT_HOOK: &str = "pixelpal://hook";
/// MCP tool calls the WebView has to animate.
pub const EVENT_MCP: &str = "pixelpal://mcp";

/// `/tmp` is world-writable, so the socket is not: without this, any local user
/// could drive someone else's companion.
const SOCKET_MODE: u32 = 0o600;

/// A slow or wedged client must not hold a reader thread forever.
const READ_TIMEOUT: Duration = Duration::from_secs(5);

/// One line on the bus.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HookEvent {
    pub event: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Easter-egg flags set by `pixelpal-emit` (HANDOFF §8): `rm -rf` seen in a
    /// tool call, and a prompt that said "please".
    ///
    /// These are fields rather than a passthrough map because this struct is a
    /// round-trip — anything not named here is silently dropped between the
    /// socket and the WebView, which is exactly how the flags went missing the
    /// first time.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub danger: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub polite: bool,
}

/// Binds the socket and forwards every line to the frontend.
///
/// Failure to bind is logged, never fatal: the pet still works as a desktop
/// companion without Claude Code wired up.
pub fn spawn(app: AppHandle) {
    std::thread::spawn(move || {
        let listener = match bind() {
            Ok(listener) => listener,
            Err(err) => {
                eprintln!("[pixelpal] event bus unavailable ({SOCKET_PATH}): {err}");
                return;
            }
        };

        for incoming in listener.incoming() {
            match incoming {
                // One short-lived connection per event, but a thread each so a
                // stalled writer cannot block the next hook.
                Ok(stream) => {
                    let app = app.clone();
                    std::thread::spawn(move || read_events(stream, &app));
                }
                Err(err) => eprintln!("[pixelpal] bus accept failed: {err}"),
            }
        }
    });
}

fn bind() -> std::io::Result<UnixListener> {
    // A socket left behind by a crash would make bind() fail with EADDRINUSE
    // forever, so clear it first. Safe because a live PixelPal holds no lock on
    // the path — and two overlays are not a supported configuration anyway.
    if fs::metadata(SOCKET_PATH).is_ok() {
        let _ = fs::remove_file(SOCKET_PATH);
    }
    let listener = UnixListener::bind(SOCKET_PATH)?;
    fs::set_permissions(SOCKET_PATH, fs::Permissions::from_mode(SOCKET_MODE))?;
    Ok(listener)
}

fn read_events(stream: UnixStream, app: &AppHandle) {
    let _ = stream.set_read_timeout(Some(READ_TIMEOUT));
    // Queries are answered on the same connection, so keep a writing half.
    let mut writer = stream.try_clone().ok();

    for line in BufReader::new(stream).lines() {
        let Ok(line) = line else { return };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        let value: Value = match serde_json::from_str(line) {
            Ok(value) => value,
            // Garbage on the bus is the sender's bug, not a reason to die.
            Err(err) => {
                eprintln!("[pixelpal] ignoring malformed bus line ({err}): {line}");
                continue;
            }
        };

        // `{"query": "..."}` expects one JSON line back.
        if let Some(query) = value.get("query").and_then(Value::as_str) {
            if let Some(writer) = writer.as_mut() {
                answer(writer, query, app);
            }
            continue;
        }

        match value.get("event").and_then(Value::as_str) {
            Some("mcp") => apply_mcp(&value, app),
            Some(_) => match serde_json::from_value::<HookEvent>(value) {
                Ok(event) => {
                    if let Err(err) = app.emit(EVENT_HOOK, event) {
                        eprintln!("[pixelpal] could not forward bus event: {err}");
                    }
                }
                Err(err) => eprintln!("[pixelpal] ignoring malformed hook event: {err}"),
            },
            None => eprintln!("[pixelpal] bus line has no event or query: {line}"),
        }
    }
}

fn answer(writer: &mut UnixStream, query: &str, app: &AppHandle) {
    let payload = match query {
        "status" => json!(app.state::<Status>().take()),
        other => json!({ "error": format!("unknown query: {other}") }),
    };
    let mut line = payload.to_string();
    line.push('\n');
    if let Err(err) = writer.write_all(line.as_bytes()) {
        eprintln!("[pixelpal] could not answer a bus query: {err}");
    }
}

/// Applies an MCP tool call.
///
/// Tools that change persisted state (character, effort) are handled here so
/// the tray, state.json and the status report stay in agreement; the rest are
/// forwarded to the overlay, which owns the animation.
fn apply_mcp(value: &Value, app: &AppHandle) {
    let tool = value["tool"].as_str().unwrap_or_default();
    let args = &value["args"];

    match tool {
        // Goes through the same path as the tray so the menu-bar face, the
        // checkmark and state.json all follow.
        "switch_character" => {
            if let Some(who) = args["who"].as_str() {
                tray::select_character(app, who);
            }
        }
        "set_effort" => {
            if let Some(level) = args["level"].as_str() {
                app.state::<Status>().set_effort(level.to_string());
            }
            forward_mcp(app, tool, args);
        }
        _ => forward_mcp(app, tool, args),
    }
}

fn forward_mcp(app: &AppHandle, tool: &str, args: &Value) {
    if let Err(err) = app.emit(EVENT_MCP, json!({ "tool": tool, "args": args })) {
        eprintln!("[pixelpal] could not forward MCP call: {err}");
    }
}

/// Removes the socket on shutdown so the next launch starts clean.
pub fn cleanup() {
    let _ = fs::remove_file(SOCKET_PATH);
}

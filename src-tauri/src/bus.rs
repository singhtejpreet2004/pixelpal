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
use std::io::{BufRead, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

/// Shared with `pixelpal-emit`; keep the two in sync.
pub const SOCKET_PATH: &str = "/tmp/pixelpal.sock";

/// The event the WebView listens for.
pub const EVENT_HOOK: &str = "pixelpal://hook";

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
    for line in BufReader::new(stream).lines() {
        let Ok(line) = line else { return };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        match serde_json::from_str::<HookEvent>(line) {
            Ok(event) => {
                if let Err(err) = app.emit(EVENT_HOOK, event) {
                    eprintln!("[pixelpal] could not forward bus event: {err}");
                }
            }
            // Garbage on the bus is the sender's bug, not a reason to die.
            Err(err) => eprintln!("[pixelpal] ignoring malformed bus line ({err}): {line}"),
        }
    }
}

/// Removes the socket on shutdown so the next launch starts clean.
pub fn cleanup() {
    let _ = fs::remove_file(SOCKET_PATH);
}

//! Native notifications, and what PixelPal does about Focus modes.
//!
//! HANDOFF §4 asks for all four channels on a `notify` — speech bubble, native
//! `UNUserNotification`, attention animation, retro SFX — and for the result to
//! be "do-not-disturb aware".
//!
//! ## How Focus awareness actually works here
//!
//! There is no public macOS API for reading Focus state. The one file that
//! holds it (`~/Library/DoNotDisturb/DB/Assertions.json`) is TCC-protected:
//! reading it needs Full Disk Access, which is an absurd thing for a desk pet
//! to ask for. So the responsibility is split:
//!
//! * **The banner** is handed to the notification centre, and macOS applies the
//!   user's Focus rules to it — silencing, summarising or holding it. That is
//!   the system being the arbiter, which is the correct citizen behaviour and
//!   needs no permission at all.
//! * **Our own alert sound** is the part macOS will not gate for us, because it
//!   comes out of our process, not out of a notification. So we suppress it
//!   ourselves whenever Focus *is* readable, and otherwise let it play.
//!
//! `focus_active()` therefore returns false when it cannot tell, and the app
//! never asks for Full Disk Access to improve that answer. If the user finds
//! the pet noisy during Focus, the master mute is one click away in the tray.

use std::fs;
use std::path::PathBuf;

use serde::Serialize;
use tauri::AppHandle;
use tauri_plugin_notification::{NotificationExt, PermissionState};

/// Where macOS keeps the currently asserted Focus mode, when it will let us
/// look. Read-only, best-effort, never required.
const ASSERTIONS_PATH: &str = "Library/DoNotDisturb/DB/Assertions.json";

/// What happened to a notification, so the overlay can decide about its sound
/// and Claude can be told the truth by the MCP layer.
#[derive(Debug, Clone, Serialize)]
pub struct NotifyReport {
    /// The native banner was handed to macOS.
    pub delivered: bool,
    /// A Focus mode is on, so the caller should stay quiet.
    pub focus_active: bool,
    /// Set when the banner could not be posted at all.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Posts a native notification.
///
/// Permission is requested here, on first use, rather than at launch — the
/// whole permission model of this app is lazy and in-context (HANDOFF §7).
pub fn post(app: &AppHandle, title: &str, body: &str) -> NotifyReport {
    let focus = focus_active();

    if !ensure_permission(app) {
        eprintln!("[pixelpal] notification suppressed: permission not granted");
        return NotifyReport {
            delivered: false,
            focus_active: focus,
            error: Some("notifications are not permitted".to_string()),
        };
    }

    match app.notification().builder().title(title).body(body).show() {
        Ok(()) => {
            eprintln!("[pixelpal] notification posted: {title}");
            NotifyReport {
                delivered: true,
                focus_active: focus,
                error: None,
            }
        }
        Err(err) => {
            // stderr as well as the return value: under `tauri dev` the WebView
            // console is behind Safari's Develop menu, and a notification that
            // silently never appears is the hardest kind of bug to report.
            eprintln!("[pixelpal] notification refused: {err}");
            NotifyReport {
                delivered: false,
                focus_active: focus,
                error: Some(err.to_string()),
            }
        }
    }
}

/// Asks for notification permission once, the first time something wants to
/// notify. A refusal is remembered by macOS, not by us.
fn ensure_permission(app: &AppHandle) -> bool {
    let notification = app.notification();
    match notification.permission_state() {
        Ok(PermissionState::Granted) => true,
        Ok(PermissionState::Denied) => false,
        // Prompt-able, or the state could not be read: ask.
        _ => matches!(
            notification.request_permission(),
            Ok(PermissionState::Granted)
        ),
    }
}

/// True when a Focus mode is definitely on. False when it is off *or* when we
/// cannot tell — see the module docs for why not-knowing is the common case.
pub fn focus_active() -> bool {
    let Some(home) = std::env::var_os("HOME") else {
        return false;
    };
    let Ok(raw) = fs::read_to_string(PathBuf::from(home).join(ASSERTIONS_PATH)) else {
        return false;
    };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return false;
    };

    // The file holds an array of assertion records; a non-empty one means some
    // Focus mode is currently asserted.
    json.get("data")
        .and_then(|data| data.get(0))
        .and_then(|entry| entry.get("storeAssertionRecords"))
        .and_then(|records| records.as_array())
        .is_some_and(|records| !records.is_empty())
}

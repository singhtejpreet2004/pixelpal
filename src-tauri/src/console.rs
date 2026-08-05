//! The pixel consoles: character select, weapon select, system info.
//!
//! These live in their own window rather than inside the overlay. The character
//! console needs far more room than the pet's window, and a real window can take
//! focus and keyboard input without the overlay having to give up the
//! click-through behaviour that stops it eating the user's clicks.

use std::sync::Mutex;
use std::time::Instant;

use serde::Serialize;
use tauri::{AppHandle, Emitter, LogicalPosition, Manager};

use crate::status::Status;
use crate::{hooks, tray, AppState, OVERLAY_LABEL};

pub const CONSOLE_LABEL: &str = "console";
/// Gap between the pet and its console.
const CONSOLE_GAP: f64 = 12.0;

/// Which console the window is currently showing, plus when the app started.
pub struct ConsoleState {
    kind: Mutex<String>,
    started: Instant,
}

impl Default for ConsoleState {
    fn default() -> Self {
        Self {
            kind: Mutex::new("info".to_string()),
            started: Instant::now(),
        }
    }
}

#[derive(Serialize)]
pub struct ConsolePayload {
    kind: String,
    character: String,
    mood: String,
    armed: Option<String>,
    effort: String,
    pokes: u32,
    strikes: u32,
    uptime: String,
    hooks_installed: bool,
    hooks_stale: bool,
}

fn format_uptime(seconds: u64) -> String {
    let (h, m, s) = (seconds / 3600, (seconds % 3600) / 60, seconds % 60);
    if h > 0 {
        format!("{h}h {m:02}m")
    } else if m > 0 {
        format!("{m}m {s:02}s")
    } else {
        format!("{s}s")
    }
}

/// Everything the console window needs to draw itself.
///
/// Note this *peeks* at the status: the poke and strike counters are Claude's
/// to consume via `get_companion_status`, and opening the info panel must not
/// quietly eat them.
#[tauri::command]
pub fn console_state(app: AppHandle) -> ConsolePayload {
    let console = app.state::<ConsoleState>();
    let status = app.state::<Status>().peek();
    let status_hooks = hooks::status();
    let kind = console
        .kind
        .lock()
        .map(|k| k.clone())
        .unwrap_or_else(|_| "info".to_string());

    ConsolePayload {
        kind,
        character: status.character,
        mood: status.mood,
        armed: status.armed,
        effort: status.effort,
        pokes: status.pokes,
        strikes: status.strikes,
        uptime: format_uptime(console.started.elapsed().as_secs()),
        hooks_installed: status_hooks.installed,
        hooks_stale: status_hooks.stale,
    }
}

/// Opens one of the consoles beside the pet.
#[tauri::command]
pub fn open_console(app: AppHandle, kind: String) -> Result<(), String> {
    {
        let console = app.state::<ConsoleState>();
        let mut guard = console
            .kind
            .lock()
            .map_err(|_| "console lock poisoned".to_string())?;
        *guard = kind;
    }

    let window = app
        .get_webview_window(CONSOLE_LABEL)
        .ok_or_else(|| "console window is missing".to_string())?;

    place_beside_pet(&app, &window);
    window.show().map_err(|err| err.to_string())?;
    window.set_focus().map_err(|err| err.to_string())?;
    // The window is reused across console kinds, so tell the page to re-read.
    let _ = window.emit("pixelpal://console-open", ());
    Ok(())
}

#[tauri::command]
pub fn close_console(app: AppHandle) {
    if let Some(window) = app.get_webview_window(CONSOLE_LABEL) {
        let _ = window.hide();
    }
}

/// Arms a weapon from the weapon console (or the tray).
#[tauri::command]
pub fn arm_weapon(app: AppHandle, weapon: String) {
    let _ = app.emit(tray::EVENT_ARM, weapon);
}

/// Switches character from the character console, through the same path as the
/// tray so the menu-bar face and state.json follow.
#[tauri::command]
pub fn choose_character(app: AppHandle, who: String) {
    tray::select_character(&app, &who);
}

/// Parks the console next to the companion, kept on screen.
fn place_beside_pet(app: &AppHandle, console: &tauri::WebviewWindow) {
    let Some(overlay) = app.get_webview_window(OVERLAY_LABEL) else {
        return;
    };
    let (Ok(origin), Ok(scale), Ok(size)) = (
        overlay.outer_position(),
        overlay.scale_factor(),
        console.outer_size(),
    ) else {
        return;
    };
    let pet = origin.to_logical::<f64>(scale);
    let console_size = size.to_logical::<f64>(scale);

    // Prefer to the left of the pet; the pet usually lives near a screen edge.
    let mut x = pet.x - console_size.width - CONSOLE_GAP;
    let mut y = pet.y - console_size.height / 3.0;

    if let Ok(Some(monitor)) = overlay.current_monitor() {
        let m_scale = monitor.scale_factor();
        let m_origin = monitor.position().to_logical::<f64>(m_scale);
        let m_size = monitor.size().to_logical::<f64>(m_scale);
        if x < m_origin.x {
            x = pet.x + CONSOLE_GAP; // no room on the left, go right
        }
        x = x.clamp(m_origin.x, m_origin.x + m_size.width - console_size.width);
        y = y.clamp(m_origin.y, m_origin.y + m_size.height - console_size.height);
    }

    let _ = console.set_position(LogicalPosition::new(x, y));
}

/// Keeps the persisted character in the status readout in step with the app.
pub fn sync_character(app: &AppHandle) {
    if let Ok(guard) = app.state::<AppState>().0.lock() {
        app.state::<Status>().set_character(guard.character.clone());
    }
}

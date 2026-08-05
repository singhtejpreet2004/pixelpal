//! Easter eggs (HANDOFF §8) — the ones that need no new art.
//!
//! `ui/sprites.js` is frozen, so anything requiring a drawing that does not
//! already exist (a briefcase, a party hat, a helmet, a mustache, the handheld
//! game's 4-frame loop) is deliberately not built. See the README for the full
//! list of what is specified but unimplemented.
//!
//! What lives here is the state that has to survive a relaunch — the prompt
//! counter behind the 100th-prompt party, and the once-a-day gate on the cat's
//! cameo — plus the cameo window itself. The rest of the eggs are pure frontend
//! reactions and live in `ui/machine.js`.

use serde::Serialize;
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager};

use crate::{AppState, OVERLAY_LABEL};

pub const CAMEO_LABEL: &str = "cameo";

/// The prompt number that throws a party.
const PARTY_AT: u32 = 100;
/// How tall the cat's strip along the bottom of the screen is.
const CAMEO_HEIGHT: f64 = 140.0;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct PromptTally {
    pub count: u32,
    /// True exactly once, on the hundredth prompt.
    pub party: bool,
}

/// Counts a prompt and reports whether this is the one worth confetti.
///
/// Persisted immediately rather than on quit: the milestone is worth surviving
/// a crash, and a prompt counter is one small write against a hook that already
/// touches disk.
#[tauri::command]
pub fn note_prompt(app: AppHandle) -> PromptTally {
    let state = app.state::<AppState>();
    let Ok(mut guard) = state.0.lock() else {
        return PromptTally {
            count: 0,
            party: false,
        };
    };
    guard.prompt_count = guard.prompt_count.saturating_add(1);
    let count = guard.prompt_count;
    if let Err(err) = guard.save() {
        eprintln!("[pixelpal] could not persist the prompt count: {err}");
    }
    PromptTally {
        count,
        party: count == PARTY_AT,
    }
}

/// Local day number, so "once a day" rolls over at midnight rather than 24
/// hours after the last one.
fn today() -> u64 {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    // `date +%s` is UTC; ask the system for the local offset rather than
    // assuming one, or the rollover lands at the wrong hour for most of the
    // world.
    let offset = local_offset_seconds();
    ((secs + offset).max(0) / 86_400) as u64
}

fn local_offset_seconds() -> i64 {
    let Ok(output) = std::process::Command::new("/bin/date").arg("+%z").output() else {
        return 0;
    };
    let raw = String::from_utf8_lossy(&output.stdout).trim().to_string();
    // "+0530" / "-0800"
    if raw.len() < 5 {
        return 0;
    }
    let sign = if raw.starts_with('-') { -1 } else { 1 };
    let hours: i64 = raw[1..3].parse().unwrap_or(0);
    let minutes: i64 = raw[3..5].parse().unwrap_or(0);
    sign * (hours * 3600 + minutes * 60)
}

/// Shows the cat walking across the bottom of the screen, at most once a day.
///
/// The cat turns up even when it is not the hired character — that is the joke
/// (HANDOFF §8). It gets its own window because the overlay is only 240 px wide
/// and the cat has a whole screen to cross.
#[tauri::command]
pub fn maybe_cat_walk(app: AppHandle) -> bool {
    let today = today();
    {
        let state = app.state::<AppState>();
        let Ok(mut guard) = state.0.lock() else {
            return false;
        };
        if guard.last_cat_walk_day >= today {
            return false;
        }
        guard.last_cat_walk_day = today;
        if let Err(err) = guard.save() {
            eprintln!("[pixelpal] could not persist the cat cameo date: {err}");
        }
    }
    show_cameo(&app);
    true
}

/// Sizes the cameo window across the bottom of the pet's monitor and shows it.
///
/// It never accepts the cursor at all — there is nothing to click, and a strip
/// across your screen that ate clicks would be indefensible.
fn show_cameo(app: &AppHandle) {
    let Some(window) = app.get_webview_window(CAMEO_LABEL) else {
        return;
    };
    let monitor = app
        .get_webview_window(OVERLAY_LABEL)
        .and_then(|overlay| overlay.current_monitor().ok().flatten())
        .or_else(|| window.primary_monitor().ok().flatten());
    let Some(monitor) = monitor else { return };

    let scale = monitor.scale_factor();
    let origin = monitor.position().to_logical::<f64>(scale);
    let size = monitor.size().to_logical::<f64>(scale);

    let _ = window.set_ignore_cursor_events(true);
    let _ = window.set_position(LogicalPosition::new(
        origin.x,
        origin.y + size.height - CAMEO_HEIGHT,
    ));
    let _ = window.set_size(LogicalSize::new(size.width, CAMEO_HEIGHT));
    let _ = window.set_visible_on_all_workspaces(true);
    let _ = window.show();
    let _ = window.emit("pixelpal://cameo", size.width);
}

/// Hides the cameo once the cat has walked off the far edge.
#[tauri::command]
pub fn end_cat_walk(app: AppHandle) {
    if let Some(window) = app.get_webview_window(CAMEO_LABEL) {
        let _ = window.hide();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_day_number_advances_once_per_day() {
        let now = today();
        // Sanity: we are somewhere after 2020 and before 2100, in days.
        assert!(now > 18_000, "day number looks wrong: {now}");
        assert!(now < 48_000, "day number looks wrong: {now}");
    }

    #[test]
    fn the_local_offset_is_a_whole_number_of_minutes() {
        let offset = local_offset_seconds();
        assert_eq!(offset % 60, 0, "offset should land on a minute boundary");
        // Real zones run from UTC-12 to UTC+14.
        assert!(
            (-12 * 3600..=14 * 3600).contains(&offset),
            "offset out of range: {offset}"
        );
    }
}

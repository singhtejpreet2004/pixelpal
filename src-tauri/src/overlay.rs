//! Click-through management for the overlay window.
//!
//! The overlay is a transparent window that is much larger than the visible
//! companion (it carries headroom for speech bubbles and hover buttons). If the
//! whole window accepted clicks it would eat clicks meant for the user's real
//! work, which is exactly what makes desktop pets annoying — so the window
//! ignores cursor events everywhere except the sprite's opaque hit-rect.
//!
//! Why poll the cursor instead of hit-testing in JS: once
//! `set_ignore_cursor_events(true)` is set the WebView stops receiving mouse
//! events entirely, so it can never observe the cursor coming back. Something
//! outside the WebView has to watch the pointer. The frontend reports the
//! current opaque bounding box (recomputed from canvas alpha on every 150 ms
//! tick), and this module compares it against the global cursor position.
//!
//! Every window call is marshalled onto the main thread: AppKit window and
//! cursor APIs are main-thread-only, and the polling cadence is cheap enough
//! that the hop is invisible.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use tauri::{AppHandle, Manager, WebviewWindow};

/// ~30 Hz. Fast enough that hover feels instant, slow enough to be free.
const POLL_INTERVAL: Duration = Duration::from_millis(33);

/// The sprite's opaque bounding box, in logical pixels relative to the window's
/// top-left corner.
#[derive(Debug, Clone, Copy)]
pub struct HitRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Default for HitRect {
    /// Before the first frame is painted the pet is not interactive; an empty
    /// rect means "click straight through", which is the safe default.
    fn default() -> Self {
        Self { x: 0.0, y: 0.0, width: 0.0, height: 0.0 }
    }
}

/// Shared click-through state, owned by Tauri and mutated from commands.
#[derive(Default)]
pub struct Interaction {
    hit_rect: Mutex<HitRect>,
    /// While the user is dragging, the pointer can outrun the window; forcing
    /// the window interactive keeps the drag from being dropped mid-gesture.
    drag_lock: AtomicBool,
    /// Mirrors the last value pushed to the window so we only call into AppKit
    /// when it actually changes.
    ignoring: AtomicBool,
}

impl Interaction {
    pub fn set_hit_rect(&self, rect: HitRect) {
        if let Ok(mut guard) = self.hit_rect.lock() {
            *guard = rect;
        }
    }

    pub fn set_drag_lock(&self, active: bool) {
        self.drag_lock.store(active, Ordering::Relaxed);
    }

    fn hit_rect(&self) -> HitRect {
        self.hit_rect.lock().map(|g| *g).unwrap_or_default()
    }
}

/// Starts the cursor watcher. Runs for the lifetime of the app.
pub fn spawn_hit_test_loop(app: AppHandle, window_label: String) {
    std::thread::spawn(move || loop {
        std::thread::sleep(POLL_INTERVAL);
        let handle = app.clone();
        let label = window_label.clone();
        // Errors here mean the event loop is gone (app quitting) — stop quietly.
        if handle
            .clone()
            .run_on_main_thread(move || update_click_through(&handle, &label))
            .is_err()
        {
            return;
        }
    });
}

fn update_click_through(app: &AppHandle, label: &str) {
    let Some(window) = app.get_webview_window(label) else { return };
    let interaction = app.state::<Interaction>();

    let should_ignore = if interaction.drag_lock.load(Ordering::Relaxed) {
        false
    } else {
        !cursor_is_over_sprite(app, &window, interaction.hit_rect())
    };

    // Only touch the window when the answer changes.
    if interaction.ignoring.swap(should_ignore, Ordering::Relaxed) != should_ignore {
        if let Err(err) = window.set_ignore_cursor_events(should_ignore) {
            eprintln!("[pixelpal] set_ignore_cursor_events failed: {err}");
            // Put the mirror back so the next tick retries rather than
            // silently leaving the window in the wrong mode.
            interaction.ignoring.store(!should_ignore, Ordering::Relaxed);
        }
    }
}

fn cursor_is_over_sprite(app: &AppHandle, window: &WebviewWindow, rect: HitRect) -> bool {
    if rect.width <= 0.0 || rect.height <= 0.0 {
        return false;
    }
    let (Ok(cursor), Ok(origin), Ok(scale)) = (
        app.cursor_position(),
        window.outer_position(),
        window.scale_factor(),
    ) else {
        return false;
    };

    // Cursor and window origin are physical; the hit-rect is logical.
    let left = origin.x as f64 + rect.x * scale;
    let top = origin.y as f64 + rect.y * scale;
    let right = left + rect.width * scale;
    let bottom = top + rect.height * scale;

    cursor.x >= left && cursor.x < right && cursor.y >= top && cursor.y < bottom
}

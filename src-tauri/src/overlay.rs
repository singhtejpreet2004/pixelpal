//! Click-through management for PixelPal's borderless windows.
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
//! The onboarding window uses the same machinery for a different reason: it
//! covers the whole screen so its cards can sit anywhere, but the sparring
//! lesson requires the *real* pet underneath to stay pokeable, so everything
//! outside the visible cards has to be click-through too. That window reports
//! several rects at once (a card and the step dots are far apart, and a single
//! union rect would swallow half the screen), which is why the interactive
//! region is a list rather than one box.
//!
//! Every window call is marshalled onto the main thread: AppKit window and
//! cursor APIs are main-thread-only, and the polling cadence is cheap enough
//! that the hop is invisible.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Deserialize;
use tauri::{AppHandle, Manager, WebviewWindow};

/// ~30 Hz. Fast enough that hover feels instant, slow enough to be free.
const POLL_INTERVAL: Duration = Duration::from_millis(33);

/// An interactive box, in logical pixels relative to the window's top-left
/// corner.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct HitRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl HitRect {
    /// Empty rects are reported routinely (a card that is not on screen yet),
    /// and an empty rect can never contain the cursor — skip them rather than
    /// letting a zero-width box match on an exact coordinate.
    fn is_empty(&self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }
}

/// Shared click-through state for one window, owned by Tauri and mutated from
/// commands.
///
/// Before the first frame is painted the region is empty, which means "click
/// straight through" — the safe default for a window the user has not been
/// shown anything in yet.
#[derive(Default)]
pub struct Interaction {
    hit_rects: Mutex<Vec<HitRect>>,
    /// While the user is dragging, the pointer can outrun the window; forcing
    /// the window interactive keeps the drag from being dropped mid-gesture.
    drag_lock: AtomicBool,
    /// Mirrors the last value pushed to the window so we only call into AppKit
    /// when it actually changes.
    ignoring: AtomicBool,
}

impl Interaction {
    pub fn set_hit_rects(&self, rects: Vec<HitRect>) {
        if let Ok(mut guard) = self.hit_rects.lock() {
            *guard = rects;
        }
    }

    pub fn set_drag_lock(&self, active: bool) {
        self.drag_lock.store(active, Ordering::Relaxed);
    }

    fn hit_rects(&self) -> Vec<HitRect> {
        self.hit_rects.lock().map(|g| g.clone()).unwrap_or_default()
    }
}

/// Every click-through window's state, keyed by window label.
///
/// Tauri's managed state is keyed by type, so two windows cannot each manage
/// their own `Interaction`; this holds both and hands out the right one.
pub struct Interactions {
    pub overlay: Arc<Interaction>,
    pub onboarding: Arc<Interaction>,
}

impl Default for Interactions {
    fn default() -> Self {
        Self {
            overlay: Arc::new(Interaction::default()),
            onboarding: Arc::new(Interaction::default()),
        }
    }
}

impl Interactions {
    /// Resolves a window label to its state. An unknown label yields None so a
    /// stray call from some future window cannot silently drive the overlay.
    pub fn for_label(&self, label: &str) -> Option<&Arc<Interaction>> {
        match label {
            crate::OVERLAY_LABEL => Some(&self.overlay),
            crate::onboarding::ONBOARDING_LABEL => Some(&self.onboarding),
            _ => None,
        }
    }
}

/// Starts a cursor watcher for one window. Runs for the lifetime of the app.
pub fn spawn_hit_test_loop(app: AppHandle, window_label: String, interaction: Arc<Interaction>) {
    std::thread::spawn(move || loop {
        std::thread::sleep(POLL_INTERVAL);
        let handle = app.clone();
        let label = window_label.clone();
        let state = interaction.clone();
        // Errors here mean the event loop is gone (app quitting) — stop quietly.
        if handle
            .clone()
            .run_on_main_thread(move || update_click_through(&handle, &label, &state))
            .is_err()
        {
            return;
        }
    });
}

fn update_click_through(app: &AppHandle, label: &str, interaction: &Interaction) {
    let Some(window) = app.get_webview_window(label) else {
        return;
    };

    let should_ignore = if interaction.drag_lock.load(Ordering::Relaxed) {
        false
    } else {
        !cursor_is_inside(app, &window, &interaction.hit_rects())
    };

    // Only touch the window when the answer changes.
    if interaction.ignoring.swap(should_ignore, Ordering::Relaxed) != should_ignore {
        if let Err(err) = window.set_ignore_cursor_events(should_ignore) {
            eprintln!("[pixelpal] set_ignore_cursor_events failed: {err}");
            // Put the mirror back so the next tick retries rather than
            // silently leaving the window in the wrong mode.
            interaction
                .ignoring
                .store(!should_ignore, Ordering::Relaxed);
        }
    }
}

fn cursor_is_inside(app: &AppHandle, window: &WebviewWindow, rects: &[HitRect]) -> bool {
    if rects.iter().all(HitRect::is_empty) {
        return false;
    }
    let (Ok(cursor), Ok(origin), Ok(scale)) = (
        app.cursor_position(),
        window.outer_position(),
        window.scale_factor(),
    ) else {
        return false;
    };

    rects.iter().filter(|rect| !rect.is_empty()).any(|rect| {
        // Cursor and window origin are physical; the hit-rects are logical.
        let left = origin.x as f64 + rect.x * scale;
        let top = origin.y as f64 + rect.y * scale;
        let right = left + rect.width * scale;
        let bottom = top + rect.height * scale;
        cursor.x >= left && cursor.x < right && cursor.y >= top && cursor.y < bottom
    })
}

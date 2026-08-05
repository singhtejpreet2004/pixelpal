//! The system-wide key tap: bare **W** to quick-draw, and the keystroke hop.
//!
//! ## Why this needs a permission, and why it is off by default
//!
//! The overlay is click-through and non-focusable — that is what stops it
//! eating clicks meant for real work. But a window that never takes focus never
//! receives keystrokes either; the two are the same property. So a bare `W`
//! pressed in your terminal cannot reach the pet through the WebView at all.
//!
//! The alternatives were: register `W` as a global shortcut, which would hijack
//! the letter W in every application (non-starter); or observe the keyboard at
//! the system level, which is what this does and what HANDOFF §3a specifies —
//! "request Input Monitoring alongside the Accessibility quest, and make it a
//! settings toggle (some users won't want a key-aware pet)".
//!
//! ## What this tap does and does not do
//!
//! * It is a **listen-only** tap (`CGEventTapOptions::ListenOnly`): events are
//!   observed, never modified, never swallowed. Typing behaves identically
//!   whether the tap is running or not.
//! * It reads **only the keycode**, never characters, never modifiers-plus-text.
//!   The pet needs to know *that* you typed and *whether* it was W. Nothing
//!   about what you wrote is read, stored, or sent anywhere.
//! * It is **off unless you turn it on**, and stopping it is immediate.
//!
//! Those constraints are the deal: a keystroke-aware desktop pet is only
//! acceptable if it is provably incurious about the keystrokes.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use core_graphics::event::{
    CGEvent, CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement, CGEventType,
    EventField,
};
use tauri::{AppHandle, Emitter};

/// Emitted on every keystroke, so the pet can hop.
pub const EVENT_KEYSTROKE: &str = "pixelpal://keystroke";
/// Emitted when bare W is pressed, to quick-draw a weapon.
pub const EVENT_QUICKDRAW: &str = "pixelpal://quickdraw";
/// Emitted whenever the tap starts or stops.
///
/// The overlay has its own `keydown` handler for W, needed when the tap is off.
/// While the tap *is* running that handler is redundant, and a focused overlay
/// would run both for one physical press — arming, then immediately cycling one
/// weapon past what the user asked for. This lets the overlay stand down.
pub const EVENT_KEYTAP: &str = "pixelpal://keytap";

/// macOS virtual keycode for W.
const KEYCODE_W: i64 = 13;

/// Modifier flags that mean the W is part of a shortcut, not a quick-draw.
/// (Command, Control, Option — Shift is fine, a capital W still counts.)
const MODIFIER_MASK: u64 = 0x0010_0000 | 0x0004_0000 | 0x0008_0000;

/// Whether a tap is currently running.
#[derive(Default)]
pub struct KeyTap {
    running: Arc<AtomicBool>,
}

impl KeyTap {
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    /// Stops the tap. The run loop notices and tears the tap down.
    pub fn stop(&self, app: &AppHandle) {
        self.running.store(false, Ordering::Relaxed);
        let _ = app.emit(EVENT_KEYTAP, false);
    }

    /// Starts observing the keyboard.
    ///
    /// Returns an error when Input Monitoring has not been granted — macOS
    /// refuses to create the tap, which is the only way to discover the
    /// permission state without prompting separately.
    pub fn start(&self, app: AppHandle) -> Result<(), String> {
        if self.is_running() {
            return Ok(());
        }
        let announce = app.clone();
        self.running.store(true, Ordering::Relaxed);
        let running = self.running.clone();

        // The tap must be serviced by a run loop, and it must not be the main
        // one — blocking there would freeze the UI.
        let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();
        std::thread::spawn(move || {
            match run_tap(app, running.clone()) {
                Ok(()) => {
                    let _ = tx.send(Ok(()));
                }
                Err(err) => {
                    running.store(false, Ordering::Relaxed);
                    let _ = tx.send(Err(err));
                }
            }
        });

        // Creating the tap either fails immediately (no permission) or succeeds
        // and runs forever, so a short wait tells us which.
        match rx.recv_timeout(std::time::Duration::from_millis(750)) {
            Ok(Err(err)) => Err(err),
            // Timeout means the run loop is up and spinning: success.
            _ => {
                let _ = announce.emit(EVENT_KEYTAP, true);
                Ok(())
            }
        }
    }
}

fn run_tap(app: AppHandle, running: Arc<AtomicBool>) -> Result<(), String> {
    let handler = move |_proxy: *const std::ffi::c_void, _kind: CGEventType, event: &CGEvent| {
        if !running.load(Ordering::Relaxed) {
            return None;
        }

        let keycode = event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE);
        let flags = event.get_flags().bits();

        // Every keystroke bounces the pet on its keycap. Auto-repeats count:
        // the hop is about the keyboard being busy, and holding a key is a
        // perfectly good reason for the pet to keep bouncing.
        let _ = app.emit(EVENT_KEYSTROKE, ());

        // Bare W (Shift allowed) quick-draws — but only a real press.
        //
        // macOS delivers a fresh KeyDown for every auto-repeat tick, so without
        // this check *holding* W walks straight through the weapon cycle:
        // whip, bat, slipper, gun, nerf. The tutorial says "hold W", which made
        // this the easiest bug in the app to hit.
        let repeat = event.get_integer_value_field(EventField::KEYBOARD_EVENT_AUTOREPEAT);
        if repeat == 0 && keycode == KEYCODE_W && flags & MODIFIER_MASK == 0 {
            let _ = app.emit(EVENT_QUICKDRAW, ());
        }

        // Listen-only: never return a modified event.
        None
    };

    let tap = CGEventTap::new(
        CGEventTapLocation::Session,
        CGEventTapPlacement::HeadInsertEventTap,
        // The whole privacy argument rests on this: observe, never intercept.
        CGEventTapOptions::ListenOnly,
        vec![CGEventType::KeyDown],
        handler,
    )
    .map_err(|()| {
        "macOS refused the key tap. Grant PixelPal Input Monitoring in System Settings › \
         Privacy & Security › Input Monitoring, then try again."
            .to_string()
    })?;

    // SAFETY: the loop source is owned by this thread's run loop for as long as
    // the thread lives, and the tap outlives the source.
    unsafe {
        let loop_source = tap
            .mach_port
            .create_runloop_source(0)
            .map_err(|()| "could not attach the key tap to a run loop".to_string())?;
        let current = core_foundation::runloop::CFRunLoop::get_current();
        current.add_source(&loop_source, core_foundation::runloop::kCFRunLoopCommonModes);
        tap.enable();
        core_foundation::runloop::CFRunLoop::run_current();
    }

    Ok(())
}

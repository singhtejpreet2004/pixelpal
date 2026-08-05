//! Onboarding — "THE HIRING PROCESS" (HANDOFF §7).
//!
//! A one-time, full-screen flow that hires the companion: boot screen, a live
//! parachute drop onto the user's real desktop, the casting call, four
//! permission quests written as employment paperwork, a sparring lesson, and
//! graduation.
//!
//! Two decisions shape this module:
//!
//! **The drop is real.** The prototype fakes a desktop with a gradient; here the
//! companion that parachutes in is the actual overlay window, landing on the
//! actual desktop. That is the entire point of the step — the user has to see
//! where the pet is going to live, on their own screen, before they are asked to
//! grant it anything.
//!
//! **The flow window is click-through.** It covers the whole screen so its cards
//! can be placed freely, but the sparring lesson teaches poking, arming and
//! dragging the *real* pet underneath. So the window reports the rects of its
//! visible cards and `overlay.rs` makes everything else transparent to the
//! cursor. Sparring against a mock pet would teach the mock pet.
//!
//! Permissions are only ever requested from inside a quest the user chose to
//! start, never at launch, and every quest is skippable — the whole flow is
//! re-runnable from the tray afterwards, so a skip costs nothing permanently.

use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewWindow};

use crate::state::Position;
use crate::{notify, overlay::HitRect, AppState, OVERLAY_LABEL};

pub const ONBOARDING_LABEL: &str = "onboarding";

/// Onboarding → overlay: which step the flow is on, so the pet can play along.
pub const EVENT_STEP: &str = "pixelpal://onboarding";
/// Overlay → onboarding: the user did one of the sparring exercises.
pub const EVENT_TUTORIAL: &str = "pixelpal://tutorial";

/// The walk home at graduation, in logical pixels per second. Slow enough to
/// read as a walk at the sprite's 150 ms step cadence.
const WALK_SPEED_PX_PER_SEC: f64 = 170.0;
/// One step per master tick, so the legs and the movement agree.
const WALK_TICK: Duration = Duration::from_millis(150);
/// Even a walk across two displays has to end; even a nudge has to be visible.
const WALK_MIN_MS: f64 = 600.0;
const WALK_MAX_MS: f64 = 3000.0;

/// How long the flow may go silent before its interactive regions are dropped.
///
/// This window covers the entire display and sits above everything, so a wedged
/// frontend is not a cosmetic problem — it is a screen the user cannot click
/// through. Releasing the cursor first, and only then hiding the window, means
/// the worst case degrades to "an odd picture" rather than "a locked desktop".
const STALL_UNBLOCK: Duration = Duration::from_secs(4);
const STALL_HIDE: Duration = Duration::from_secs(15);
const WATCHDOG_INTERVAL: Duration = Duration::from_secs(1);

/// Liveness and walk state for the flow.
#[derive(Default)]
pub struct FlowState {
    /// When the frontend last said it was alive. `None` while the flow is shut.
    beat: Mutex<Option<Instant>>,
    /// Set when something should abandon the walk home — the user grabbing the
    /// pet mid-stroll, or the flow being restarted.
    walk_cancelled: AtomicBool,
}

impl FlowState {
    fn beat(&self) {
        if let Ok(mut guard) = self.beat.lock() {
            *guard = Some(Instant::now());
        }
    }

    fn silence(&self) -> Option<Duration> {
        self.beat.lock().ok()?.map(|at| at.elapsed())
    }

    fn stop_watching(&self) {
        if let Ok(mut guard) = self.beat.lock() {
            *guard = None;
        }
    }

    /// Abandons any walk in progress. Called when the user takes over.
    pub fn cancel_walk(&self) {
        self.walk_cancelled.store(true, Ordering::Relaxed);
    }
}

/// Where the overlay is, expressed in the onboarding window's own coordinate
/// space so the flow can flash a landing target over it without knowing
/// anything about monitor layout.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct OverlayFrame {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

// ---------- window ----------

/// Shows the hiring process, sized to cover the display the pet lives on.
///
/// Full-screen by geometry rather than by `set_fullscreen`: a real fullscreen
/// window gets its own Space, which would hide the desktop and the overlay we
/// are trying to show off.
#[tauri::command]
pub fn onboarding_open(app: AppHandle) -> Result<(), String> {
    let window = app
        .get_webview_window(ONBOARDING_LABEL)
        .ok_or_else(|| "onboarding window is missing".to_string())?;

    cover_pet_monitor(&app, &window);
    park_pet_for_the_flow(&app);

    // Join every Space for the same reason the overlay does: the flow should
    // not be stranded on the desktop the app happened to launch on.
    if let Err(err) = window.set_visible_on_all_workspaces(true) {
        eprintln!("[pixelpal] onboarding could not join all Spaces: {err}");
    }
    // Start the clock before the window is shown, so a page that never boots is
    // already being watched rather than being trusted indefinitely.
    app.state::<FlowState>().beat();
    window.show().map_err(|err| err.to_string())?;
    window.set_focus().map_err(|err| err.to_string())?;
    let _ = window.emit("pixelpal://onboarding-open", ());
    // stderr, for the same reason notify.rs logs there: under `tauri dev` the
    // WebView console is behind Safari's Develop menu, and a flow that silently
    // fails to appear is indistinguishable from one that was never started.
    eprintln!("[pixelpal] hiring process opened");
    Ok(())
}

/// Parks the companion on the right of the screen for the duration of the flow.
///
/// Ergonomics: the sparring checklist sits in the bottom-left corner, and a pet
/// whose saved home is also on the left would stand on top of the card the user
/// is being asked to read and work through. Putting it opposite the checklist
/// means both are visible at once for the whole lesson.
///
/// Deliberately not persisted, and deliberately not the drag path — the user's
/// real corner is untouched in state.json, which is what the walk home at
/// graduation returns to. Snapping rather than animating is fine: the boot
/// screen is covering the display when this runs.
fn park_pet_for_the_flow(app: &AppHandle) {
    let Some(window) = app.get_webview_window(OVERLAY_LABEL) else {
        return;
    };
    let Some(corner) = default_corner(&window) else {
        return;
    };
    if let Err(err) = window.set_position(LogicalPosition::new(corner.x, corner.y)) {
        eprintln!("[pixelpal] could not park the companion for onboarding: {err}");
    }
}

/// Sizes and positions the flow over whichever monitor currently holds the pet.
fn cover_pet_monitor(app: &AppHandle, window: &WebviewWindow) {
    let monitor = app
        .get_webview_window(OVERLAY_LABEL)
        .and_then(|overlay| overlay.current_monitor().ok().flatten())
        .or_else(|| window.primary_monitor().ok().flatten());
    let Some(monitor) = monitor else { return };

    let scale = monitor.scale_factor();
    let origin = monitor.position().to_logical::<f64>(scale);
    let size = monitor.size().to_logical::<f64>(scale);

    if let Err(err) = window.set_position(LogicalPosition::new(origin.x, origin.y)) {
        eprintln!("[pixelpal] could not place the hiring process: {err}");
    }
    if let Err(err) = window.set_size(LogicalSize::new(size.width, size.height)) {
        eprintln!("[pixelpal] could not size the hiring process: {err}");
    }
}

/// Whether the flow is on screen right now.
///
/// The page asks this once at startup because it cannot rely on the
/// `onboarding-open` event: on a fresh install the window is shown during
/// `setup`, which can easily beat the WebView to registering its listener. A
/// missed event would leave the flow loaded but inert.
#[tauri::command]
pub fn onboarding_visible(app: AppHandle) -> bool {
    app.get_webview_window(ONBOARDING_LABEL)
        .and_then(|window| window.is_visible().ok())
        .unwrap_or(false)
}

/// Whether the Claude Code CLI is installed.
///
/// PixelPal mirrors Claude Code specifically, not the Claude desktop app: the
/// entire push half is hooks in `~/.claude/settings.json`, which is a CLI
/// feature the desktop app has no equivalent of. Someone with only the desktop
/// app can otherwise complete the whole hiring process — granting Accessibility
/// and Input Monitoring along the way — and end up with a pet that never
/// animates and no clue why. The flow says so up front instead.
#[tauri::command]
pub fn claude_code_installed() -> bool {
    crate::mcp::claude_binary().is_some()
}

/// The frontend saying it is still alive. See `STALL_UNBLOCK`.
#[tauri::command]
pub fn onboarding_heartbeat(app: AppHandle) {
    app.state::<FlowState>().beat();
}

/// Re-asserts keyboard focus during the sparring lesson.
///
/// Clicking the pet can hand key focus to the overlay window, and the lesson
/// asks the user to press W. The system-wide key tap covers that from anywhere,
/// but Input Monitoring is skippable — so the flow takes its focus back rather
/// than leaving an exercise that silently cannot be completed.
#[tauri::command]
pub fn onboarding_focus(app: AppHandle) {
    if let Some(window) = app.get_webview_window(ONBOARDING_LABEL) {
        if window.is_visible().unwrap_or(false) {
            let _ = window.set_focus();
        }
    }
}

/// Watches for a frontend that has stopped talking, and gets the user's screen
/// back if it has.
pub fn spawn_watchdog(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(WATCHDOG_INTERVAL);

        // Only ever watch a window the user can actually see. Tauri creates the
        // flow window at launch and merely hides it, so its page is alive and
        // running timers on every single run — and WebKit throttles or suspends
        // timers in a hidden window, which would look exactly like a stall.
        // Watching an invisible window can only ever produce false alarms.
        let visible = app
            .get_webview_window(ONBOARDING_LABEL)
            .and_then(|window| window.is_visible().ok())
            .unwrap_or(false);
        if !visible {
            app.state::<FlowState>().stop_watching();
            continue;
        }

        let Some(silence) = app.state::<FlowState>().silence() else {
            continue;
        };
        if silence < STALL_UNBLOCK {
            continue;
        }

        if let Some(interaction) = app
            .state::<crate::overlay::Interactions>()
            .for_label(ONBOARDING_LABEL)
        {
            interaction.set_hit_rects(Vec::new());
        }

        if silence < STALL_HIDE {
            continue;
        }
        eprintln!("[pixelpal] the hiring process stopped responding; closing it");
        app.state::<FlowState>().stop_watching();
        let handle = app.clone();
        // Left un-onboarded on purpose: a flow that died is a flow to retry,
        // not one to mark as completed.
        let _ = app.clone().run_on_main_thread(move || {
            if let Some(window) = handle.get_webview_window(ONBOARDING_LABEL) {
                let _ = window.hide();
            }
            let _ = handle.emit_to(OVERLAY_LABEL, EVENT_STEP, "finished");
        });
    });
}

/// Announces the current step to the overlay, so the pet plays its part
/// (parachuting on the drop, entering tutorial mode for sparring).
#[tauri::command]
pub fn onboarding_step(app: AppHandle, step: String) {
    let _ = app.emit_to(OVERLAY_LABEL, EVENT_STEP, step);
}

/// Relays a completed sparring exercise from the overlay to the checklist.
#[tauri::command]
pub fn tutorial_event(app: AppHandle, kind: String) {
    let _ = app.emit_to(ONBOARDING_LABEL, EVENT_TUTORIAL, kind);
}

/// The overlay's rect in the flow window's coordinates, for the landing target.
#[tauri::command]
pub fn onboarding_overlay_frame(app: AppHandle) -> Option<OverlayFrame> {
    let overlay = app.get_webview_window(OVERLAY_LABEL)?;
    let window = app.get_webview_window(ONBOARDING_LABEL)?;

    let scale = overlay.scale_factor().ok()?;
    let pet = overlay.outer_position().ok()?.to_logical::<f64>(scale);
    let size = overlay.outer_size().ok()?.to_logical::<f64>(scale);
    let flow = window.outer_position().ok()?.to_logical::<f64>(scale);

    Some(OverlayFrame {
        x: pet.x - flow.x,
        y: pet.y - flow.y,
        width: size.width,
        height: size.height,
    })
}

/// Ends the flow: remembers that hiring happened, hides the window, walks the
/// pet home, and (optionally) opens Claude Code.
///
/// `launch` is false when the user bailed out with SKIP ALL — skipping the
/// tutorial should not also throw a terminal window at them. `remember` is
/// false for Escape, which means "not now" rather than "never": the flow comes
/// back on the next launch.
#[tauri::command]
pub fn onboarding_finish(
    app: AppHandle,
    launch: bool,
    remember: bool,
) -> Result<Option<String>, String> {
    // Getting out of the user's way happens first and cannot fail. Persisting
    // the flag is done after, and a failure there is logged rather than
    // returned: a full disk is a reason to run the hiring process again next
    // launch, never a reason to trap someone under a full-screen window.
    app.state::<FlowState>().stop_watching();
    if let Some(window) = app.get_webview_window(ONBOARDING_LABEL) {
        let _ = window.hide();
    }
    // Clear the flow's interactive region, or the hidden window would keep
    // claiming the cursor over wherever its last card was.
    if let Some(interaction) = app
        .state::<crate::overlay::Interactions>()
        .for_label(ONBOARDING_LABEL)
    {
        interaction.set_hit_rects(Vec::new());
    }

    // `remember: false` is Escape — "not now", which must leave the flow to
    // return next launch. A stray keypress on a window that just took focus
    // should never be able to permanently retire the hiring process; only
    // finishing it, or explicitly choosing SKIP ALL, does that.
    if remember {
        match app.state::<AppState>().0.lock() {
            Ok(mut guard) => {
                guard.onboarded = true;
                if let Err(err) = guard.save() {
                    eprintln!("[pixelpal] could not record that onboarding finished: {err}");
                }
            }
            Err(_) => eprintln!("[pixelpal] state lock poisoned; onboarding will run again"),
        }
    }

    let _ = app.emit_to(OVERLAY_LABEL, EVENT_STEP, "finished");
    crate::tray::pulse(&app);
    walk_home(app.clone());

    if !launch {
        return Ok(None);
    }
    // A terminal that will not open is not a reason to fail graduation.
    match launch_claude() {
        Ok(message) => Ok(Some(message)),
        Err(err) => {
            eprintln!("[pixelpal] could not open Claude Code: {err}");
            Ok(Some(err))
        }
    }
}

// ---------- the quests ----------

/// Quest 2 — "give me a voice". Asks for notification permission by using it:
/// the grant is immediately followed by the companion abusing it (HANDOFF §7).
#[tauri::command]
pub fn quest_notifications(app: AppHandle) -> Result<String, String> {
    let report = notify::post(&app, "PIXEL PAL", "testing. hi.");
    if report.delivered {
        Ok("notifications granted".to_string())
    } else {
        Err(report
            .error
            .unwrap_or_else(|| "notifications were not granted".to_string()))
    }
}

/// Quest 3 — "let me type (for the whip)". Two permissions, one card, because
/// they buy one feature between them: Accessibility lets the whip type into the
/// terminal, Input Monitoring lets a bare W reach the pet from another app.
///
/// Accessibility cannot be queried without also being requested, so it is
/// probed with the most harmless System Events call there is. macOS shows its
/// own dialog on the first probe; on later runs a refusal is silent, which is
/// why the error text points at System Settings instead of pretending.
#[tauri::command]
pub fn quest_accessibility(app: AppHandle) -> Result<String, String> {
    let accessibility = probe_accessibility();
    let keytap = app
        .state::<crate::keytap::KeyTap>()
        .start(app.clone())
        .map(|()| true);

    if let Ok(true) = keytap {
        // Only persist the toggle once the tap actually came up, so a denied
        // permission does not leave the setting claiming to be on.
        if let Ok(mut guard) = app.state::<AppState>().0.lock() {
            guard.keytap_enabled = true;
            if let Err(err) = guard.save() {
                eprintln!("[pixelpal] could not persist the key tap setting: {err}");
            }
        }
    }

    match (accessibility, keytap) {
        (Ok(()), Ok(true)) => Ok("accessibility + input monitoring granted".to_string()),
        (Ok(()), Err(err)) => Err(format!(
            "Accessibility is on, but Input Monitoring is not: {err}"
        )),
        (Err(err), Ok(true)) => Err(format!(
            "Input Monitoring is on, but Accessibility is not: {err}"
        )),
        (Err(err), _) => Err(err),
        _ => Err("neither permission was granted".to_string()),
    }
}

fn probe_accessibility() -> Result<(), String> {
    let output = Command::new("/usr/bin/osascript")
        .arg("-e")
        .arg(r#"tell application "System Events" to get name of first application process"#)
        .output()
        .map_err(|err| format!("osascript unavailable: {err}"))?;

    if output.status.success() {
        return Ok(());
    }
    Err(
        "macOS has not granted Accessibility. Open Privacy & Security → Accessibility \
         and switch PixelPal on."
            .to_string(),
    )
}

/// Opens a Privacy pane in System Settings, for the case macOS will not show
/// its prompt a second time.
#[tauri::command]
pub fn open_privacy_settings(pane: String) -> Result<(), String> {
    let anchor = privacy_anchor(&pane).ok_or_else(|| format!("unknown settings pane: {pane}"))?;

    Command::new("/usr/bin/open")
        .arg(format!(
            "x-apple.systempreferences:com.apple.preference.security?{anchor}"
        ))
        .status()
        .map_err(|err| format!("could not open System Settings: {err}"))?;
    Ok(())
}

/// Maps a pane name to its System Settings anchor.
///
/// An allowlist rather than the caller's string, because the result is
/// interpolated into a URL that opens a system app — and the set of panes this
/// flow ever needs is exactly these three.
fn privacy_anchor(pane: &str) -> Option<&'static str> {
    match pane {
        "accessibility" => Some("Privacy_Accessibility"),
        "input-monitoring" => Some("Privacy_ListenEvent"),
        "notifications" => Some("Privacy_Notifications"),
        _ => None,
    }
}

// ---------- first day ----------

/// Opens the user's terminal and starts Claude Code in it.
///
/// Three things this deliberately does not guess at:
///
/// **Whether Claude Code is installed.** The CLI is located first, by the same
/// lookup the MCP registration uses. If it is not there we open nothing at all
/// — a terminal window containing `command not found` is a worse ending than an
/// honest message.
///
/// **Where it is.** The absolute path is scripted rather than a bare `claude`,
/// so the login shell's PATH is irrelevant. A GUI app's environment is not the
/// user's shell environment, and that mismatch is the classic way this kind of
/// hand-off fails silently.
///
/// **Which terminal.** `do script` is the only way to put a command into a
/// *new* session and only Terminal and iTerm implement it. `TERM_PROGRAM` is
/// unset entirely for a bundled `.app` launched from Finder, so a running iTerm
/// is treated as the answer before falling back to Terminal, which every Mac
/// has. The result names the app it used rather than silently surprising anyone.
fn launch_claude() -> Result<String, String> {
    let claude = crate::mcp::claude_binary()
        .ok_or("could not find the `claude` CLI, so nothing was opened")?;
    let app_name = preferred_terminal();

    let script = format!(
        r#"tell application "{app_name}"
    activate
    do script "{}"
end tell"#,
        crate::injector::escape_applescript(&claude.display().to_string())
    );

    let output = Command::new("/usr/bin/osascript")
        .arg("-e")
        .arg(script)
        .output()
        .map_err(|err| format!("osascript unavailable: {err}"))?;

    if output.status.success() {
        Ok(format!("opened claude in {app_name}"))
    } else {
        Err(format!(
            "could not open {app_name}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

fn preferred_terminal() -> &'static str {
    match std::env::var("TERM_PROGRAM").as_deref() {
        Ok("iTerm.app") => return "iTerm",
        Ok("Apple_Terminal") => return "Terminal",
        _ => {}
    }
    if ["iTerm2", "iTerm"].iter().any(|name| is_running(name)) {
        return "iTerm";
    }
    "Terminal"
}

fn is_running(process: &str) -> bool {
    Command::new("/usr/bin/pgrep")
        .args(["-x", process])
        .output()
        .is_ok_and(|out| out.status.success())
}

/// Walks the pet from wherever the sparring lesson left it back to its saved
/// corner (HANDOFF §7 step 6).
///
/// The tutorial drag is deliberately a rehearsal — `ui/main.js` does not persist
/// it — so "home" is the position the user actually chose before onboarding, or
/// the default corner on a fresh install. The overlay is told to play its walk
/// cycle for exactly as long as the window is moving.
pub fn walk_home(app: AppHandle) {
    let Some(window) = app.get_webview_window(OVERLAY_LABEL) else {
        return;
    };
    let saved = app
        .state::<AppState>()
        .0
        .lock()
        .ok()
        .and_then(|s| s.position);

    let Some(target) = saved.or_else(|| default_corner(&window)) else {
        return;
    };
    let (Ok(scale), Ok(origin)) = (window.scale_factor(), window.outer_position()) else {
        return;
    };
    let from = origin.to_logical::<f64>(scale);

    let distance = ((target.x - from.x).powi(2) + (target.y - from.y).powi(2)).sqrt();
    if distance < 1.0 {
        return;
    }
    let duration = (distance / WALK_SPEED_PX_PER_SEC * 1000.0).clamp(WALK_MIN_MS, WALK_MAX_MS);
    let steps = (duration / WALK_TICK.as_millis() as f64).round().max(1.0) as u32;

    app.state::<FlowState>()
        .walk_cancelled
        .store(false, Ordering::Relaxed);
    let _ = app.emit_to(OVERLAY_LABEL, EVENT_STEP, "walk");
    std::thread::spawn(move || {
        for step in 1..=steps {
            std::thread::sleep(WALK_TICK);
            // The user grabbing the pet outranks the choreography: nothing is
            // worse than a window that fights the cursor holding it.
            if app
                .state::<FlowState>()
                .walk_cancelled
                .load(Ordering::Relaxed)
            {
                let _ = app.emit_to(OVERLAY_LABEL, EVENT_STEP, "arrived");
                return;
            }
            let t = f64::from(step) / f64::from(steps);
            let x = from.x + (target.x - from.x) * t;
            let y = from.y + (target.y - from.y) * t;
            let handle = app.clone();
            if handle
                .clone()
                .run_on_main_thread(move || {
                    if let Some(window) = handle.get_webview_window(OVERLAY_LABEL) {
                        let _ = window.set_position(LogicalPosition::new(x, y));
                    }
                })
                .is_err()
            {
                return; // app is quitting
            }
        }
        let _ = app.emit_to(OVERLAY_LABEL, EVENT_STEP, "arrived");
    });
}

/// The bottom-right corner of the pet's current monitor, matching where
/// `place_window` parks a companion that has never been moved.
fn default_corner(window: &WebviewWindow) -> Option<Position> {
    let monitor = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten())?;
    let scale = monitor.scale_factor();
    let origin = monitor.position().to_logical::<f64>(scale);
    let screen = monitor.size().to_logical::<f64>(scale);
    let size = window.outer_size().ok()?.to_logical::<f64>(scale);

    Some(Position {
        x: origin.x + screen.width - size.width - crate::DEFAULT_MARGIN,
        y: origin.y + screen.height - size.height - crate::DEFAULT_MARGIN,
    })
}

/// Reports the flow window's interactive regions — its visible cards. Separate
/// from the overlay's single-rect command because this window's clickable areas
/// are genuinely disjoint (a card in the middle, the step dots in a corner) and
/// their union would be most of the screen.
#[tauri::command]
pub fn set_hit_rects(
    window: WebviewWindow,
    interactions: tauri::State<'_, crate::overlay::Interactions>,
    rects: Vec<HitRect>,
) {
    if let Some(interaction) = interactions.for_label(window.label()) {
        interaction.set_hit_rects(rects);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_quest_pane_the_flow_offers_resolves() {
        // ui/onboarding.js only ever passes these two; a rename on either side
        // would otherwise fail silently as an unopened settings window.
        assert_eq!(
            privacy_anchor("accessibility"),
            Some("Privacy_Accessibility")
        );
        assert_eq!(
            privacy_anchor("notifications"),
            Some("Privacy_Notifications")
        );
        assert_eq!(
            privacy_anchor("input-monitoring"),
            Some("Privacy_ListenEvent")
        );
    }

    #[test]
    fn an_unknown_pane_is_refused_rather_than_interpolated() {
        assert_eq!(privacy_anchor("Privacy_Camera"), None);
        assert_eq!(privacy_anchor(""), None);
        assert_eq!(privacy_anchor("accessibility&evil"), None);
    }
}

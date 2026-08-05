//! PixelPal — a pixel companion that lives on the macOS desktop and mirrors
//! what Claude Code is doing in your terminal.
//!
//! M1 scope: the transparent always-on-top overlay, the sprite runtime's host
//! window, click-through hit-testing, drag-to-move, and position persistence.

mod bus;
mod console;
mod easter;
mod hooks;
mod injector;
mod keytap;
mod mcp;
mod notify;
mod onboarding;
mod overlay;
mod state;
mod status;
mod tray;

use console::ConsoleState;
use overlay::{HitRect, Interactions};
use state::{PersistedState, Position};
use status::Status;

use std::sync::Mutex;

use tauri::{LogicalPosition, Manager, WebviewWindow};
use tauri_plugin_global_shortcut::{Code, Modifiers, Shortcut, ShortcutState};

pub const OVERLAY_LABEL: &str = "overlay";
/// Gap from the screen edges when the pet has never been placed by the user.
pub(crate) const DEFAULT_MARGIN: f64 = 48.0;

/// The live, in-memory copy of what will be written to state.json.
pub struct AppState(pub Mutex<PersistedState>);

#[tauri::command]
fn load_overlay_state(app_state: tauri::State<'_, AppState>) -> PersistedState {
    app_state.0.lock().map(|s| s.clone()).unwrap_or_default()
}

/// Moves the overlay. Called continuously while dragging, so it must stay
/// cheap — persistence happens once on drop, not on every pointer sample.
#[tauri::command]
fn move_overlay(window: WebviewWindow, x: f64, y: f64) -> Result<(), String> {
    window
        .set_position(LogicalPosition::new(x, y))
        .map_err(|err| err.to_string())
}

/// Records where the pet was dropped and flushes it to disk.
#[tauri::command]
fn save_position(app_state: tauri::State<'_, AppState>, x: f64, y: f64) -> Result<(), String> {
    let mut guard = app_state
        .0
        .lock()
        .map_err(|_| "state lock poisoned".to_string())?;
    guard.position = Some(Position { x, y });
    guard.save().map_err(|err| err.to_string())
}

/// The frontend reports the sprite's opaque bounding box after every paint.
///
/// The calling window identifies itself, so the overlay and the onboarding flow
/// each drive their own click-through state without being able to touch the
/// other's.
#[tauri::command]
fn set_hit_rect(
    window: WebviewWindow,
    interactions: tauri::State<'_, Interactions>,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) {
    if let Some(interaction) = interactions.for_label(window.label()) {
        interaction.set_hit_rects(vec![HitRect {
            x,
            y,
            width,
            height,
        }]);
    }
}

#[tauri::command]
fn set_drag(app: tauri::AppHandle, window: WebviewWindow, active: bool) {
    if let Some(interaction) = app.state::<Interactions>().for_label(window.label()) {
        interaction.set_drag_lock(active);
    }
    // Grabbing the pet during the graduation walk stops the walk. The user's
    // hand always wins over an animation.
    if active {
        app.state::<onboarding::FlowState>().cancel_walk();
    }
}

#[tauri::command]
fn quit_app(app: tauri::AppHandle) {
    app.exit(0);
}

/// Installs PixelPal's hooks into ~/.claude/settings.json. Backs up first and
/// is safe to run repeatedly. Driven by the tray today, by onboarding in M7.
#[tauri::command]
fn install_hooks() -> Result<hooks::InstallReport, String> {
    hooks::install()
}

#[tauri::command]
fn uninstall_hooks() -> Result<(), String> {
    hooks::uninstall()
}

#[tauri::command]
fn hooks_status() -> hooks::HookStatus {
    hooks::status()
}

/// Registers the MCP server with Claude Code, so Claude can talk to its body.
#[tauri::command]
fn install_mcp() -> Result<String, String> {
    mcp::install()
}

/// The overlay pushes its mode here so `get_companion_status` can answer
/// truthfully — the mode machine lives in the WebView, but MCP asks Rust.
#[tauri::command]
fn report_mood(status: tauri::State<'_, Status>, mood: String, armed: Option<String>) {
    status.set_mood(mood, armed);
}

#[tauri::command]
fn note_poke(status: tauri::State<'_, Status>) {
    status.note_poke();
}

#[tauri::command]
fn note_strike(status: tauri::State<'_, Status>) {
    status.note_strike();
}

/// Types a weapon's prompt into the live Claude Code session.
///
/// The prompt text comes from the frontend so `ui/characters.js` stays the one
/// place the companion's words live. Rust only decides whether it is allowed to
/// type, and how.
#[tauri::command]
fn strike(app: tauri::AppHandle, prompt: String) -> Result<String, String> {
    let state = app.state::<AppState>();
    let (enabled, confirmed) = {
        let guard = state
            .0
            .lock()
            .map_err(|_| "state lock poisoned".to_string())?;
        (guard.injection_enabled, guard.injection_confirmed)
    };

    if !enabled {
        return Ok("prompt injection is switched off".to_string());
    }
    if !confirmed {
        // Asks before PixelPal ever types into a terminal for the first time.
        // The strike still lands visually; only the typing waits for consent.
        confirm_injection(app);
        return Ok("waiting for you to allow prompt injection".to_string());
    }

    let target = app.state::<injector::Target>().get();
    injector::inject(&prompt, target).map(|delivery| delivery.describe())
}

/// Remembers which app a strike should type into.
///
/// Called when a weapon is armed, not when it lands: arming usually happens
/// from the keyboard while the user is still looking at their terminal, whereas
/// the click that lands the strike is exactly the thing that can pull focus to
/// PixelPal. See injector.rs for the failure this prevents.
#[tauri::command]
fn capture_injection_target(app: tauri::AppHandle) {
    injector::capture_target(&app.state::<injector::Target>());
}

/// THE GUN, on a hit. Destructive, and only ever reached after the frontend has
/// confirmed with the user.
#[tauri::command]
fn strike_kill_session() -> Result<String, String> {
    injector::kill_claude_session().map(|()| "session terminated".to_string())
}

#[tauri::command]
fn set_effort_level(status: tauri::State<'_, Status>, level: String) {
    status.set_effort(level);
}

/// Turns the system-wide key tap on or off and remembers the choice.
///
/// Enabling can fail: macOS refuses to create the tap until PixelPal has Input
/// Monitoring, and that refusal is the only way to learn the permission state.
/// The error text tells the user where to grant it.
#[tauri::command]
fn set_keytap_enabled(app: tauri::AppHandle, enabled: bool) -> Result<bool, String> {
    let tap = app.state::<keytap::KeyTap>();
    if enabled {
        tap.start(app.clone())?;
    } else {
        tap.stop(&app);
    }

    let state = app.state::<AppState>();
    let mut guard = state
        .0
        .lock()
        .map_err(|_| "state lock poisoned".to_string())?;
    guard.keytap_enabled = enabled;
    guard.save().map_err(|err| err.to_string())?;
    Ok(enabled)
}

#[tauri::command]
fn keytap_enabled(app: tauri::AppHandle) -> bool {
    app.state::<keytap::KeyTap>().is_running()
}

/// Delivers a notification: native banner (Focus-gated by macOS) plus whatever
/// the overlay does locally — bubble, wave, alert sound.
#[tauri::command]
fn notify_native(app: tauri::AppHandle, title: String, body: String) -> notify::NotifyReport {
    notify::post(&app, &title, &body)
}

#[tauri::command]
fn injection_settings(app: tauri::AppHandle) -> Result<(bool, bool), String> {
    let state = app.state::<AppState>();
    let guard = state
        .0
        .lock()
        .map_err(|_| "state lock poisoned".to_string())?;
    Ok((guard.injection_enabled, guard.injection_confirmed))
}

/// First-strike consent. Separate from the settings toggle: the toggle is a
/// preference, this is informed consent for a thing that types on your keyboard.
fn confirm_injection(app: tauri::AppHandle) {
    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
    app.clone()
        .dialog()
        .message(
            "Hitting the companion types a prompt into your live Claude Code session — \
             it will try tmux first, then synthesise keystrokes into the frontmost terminal, \
             and fall back to copying the text for you to paste.\n\nAllow PixelPal to do this?",
        )
        .title("Let the whip type for you?")
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(
            "Allow".into(),
            "Not now".into(),
        ))
        .show(move |allowed| {
            let state = app.state::<AppState>();
            let Ok(mut guard) = state.0.lock() else {
                return;
            };
            guard.injection_confirmed = allowed;
            guard.injection_enabled = allowed;
            if let Err(err) = guard.save() {
                eprintln!("[pixelpal] could not persist injection consent: {err}");
            }
        });
}

pub fn run() {
    let persisted = PersistedState::load();

    // ⌥⌘P summons or hides the pet from anywhere (HANDOFF §6).
    let summon = Shortcut::new(Some(Modifiers::ALT | Modifiers::SUPER), Code::KeyP);

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_shortcut(summon)
                .expect("⌥⌘P is a valid shortcut")
                .with_handler(move |app, shortcut, event| {
                    if event.state() == ShortcutState::Pressed && shortcut == &summon {
                        tray::toggle_overlay(app);
                    }
                })
                .build(),
        )
        .manage(AppState(Mutex::new(persisted)))
        .manage(Interactions::default())
        .manage(Status::default())
        .manage(ConsoleState::default())
        .manage(keytap::KeyTap::default())
        .manage(onboarding::FlowState::default())
        .manage(injector::Target::default())
        .invoke_handler(tauri::generate_handler![
            load_overlay_state,
            move_overlay,
            save_position,
            set_hit_rect,
            set_drag,
            quit_app,
            install_hooks,
            uninstall_hooks,
            hooks_status,
            install_mcp,
            report_mood,
            note_poke,
            note_strike,
            console::console_state,
            console::open_console,
            console::close_console,
            console::arm_weapon,
            console::choose_character,
            strike,
            capture_injection_target,
            strike_kill_session,
            set_effort_level,
            injection_settings,
            set_keytap_enabled,
            keytap_enabled,
            notify_native,
            easter::note_prompt,
            easter::maybe_cat_walk,
            easter::end_cat_walk,
            onboarding::onboarding_open,
            onboarding::onboarding_heartbeat,
            onboarding::claude_code_installed,
            onboarding::onboarding_visible,
            onboarding::onboarding_focus,
            onboarding::onboarding_step,
            onboarding::onboarding_finish,
            onboarding::onboarding_overlay_frame,
            onboarding::tutorial_event,
            onboarding::quest_notifications,
            onboarding::quest_accessibility,
            onboarding::open_privacy_settings,
            onboarding::set_hit_rects,
        ])
        .setup(|app| {
            // No dock icon, no app menu — PixelPal is a menu-bar citizen.
            // (The tray itself arrives in M2; the policy belongs here so the
            // dock never flashes an icon on launch.)
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let window = app
                .get_webview_window(OVERLAY_LABEL)
                .expect("overlay window is declared in tauri.conf.json");

            // The pet should follow you between Spaces rather than being
            // stranded on the desktop it was launched from.
            if let Err(err) = window.set_visible_on_all_workspaces(true) {
                eprintln!("[pixelpal] could not join all Spaces: {err}");
            }

            let saved = app
                .state::<AppState>()
                .0
                .lock()
                .ok()
                .and_then(|s| s.position);
            place_window(&window, saved);

            console::sync_character(app.handle());

            // Restart the key tap only if the user had switched it on. A silent
            // failure here is right: the permission may have been revoked since
            // last launch, and the tray checkbox will show it as off.
            if app
                .state::<AppState>()
                .0
                .lock()
                .map(|s| s.keytap_enabled)
                .unwrap_or(false)
            {
                if let Err(err) = app.state::<keytap::KeyTap>().start(app.handle().clone()) {
                    eprintln!("[pixelpal] key tap not restarted: {err}");
                }
            }

            tray::build(app.handle())?;
            bus::spawn(app.handle().clone());

            let interactions = app.state::<Interactions>();
            overlay::spawn_hit_test_loop(
                app.handle().clone(),
                OVERLAY_LABEL.to_string(),
                interactions.overlay.clone(),
            );
            overlay::spawn_hit_test_loop(
                app.handle().clone(),
                onboarding::ONBOARDING_LABEL.to_string(),
                interactions.onboarding.clone(),
            );

            onboarding::spawn_watchdog(app.handle().clone());

            // The hiring process runs on a fresh install and never again unless
            // asked for. It is the only thing that ever requests a permission,
            // which is what keeps launch itself dialog-free (HANDOFF §7).
            if !app
                .state::<AppState>()
                .0
                .lock()
                .map(|s| s.onboarded)
                .unwrap_or(true)
            {
                if let Err(err) = onboarding::onboarding_open(app.handle().clone()) {
                    eprintln!("[pixelpal] could not start onboarding: {err}");
                }
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building PixelPal")
        .run(|_app, event| {
            // Leave no stale socket behind for the next launch to trip over.
            if matches!(event, tauri::RunEvent::Exit) {
                bus::cleanup();
            }
        });
}

/// Restores the saved position, or parks the pet in the bottom-right corner on
/// first run. A saved position that no longer lands on any monitor (external
/// display unplugged) falls back to the default rather than stranding the pet
/// off-screen, and one that hangs off an edge is pulled back on — the sprite
/// lives at the bottom of a 220 px window, so a window dropped 100 px above the
/// bottom of the screen is a pet you can neither see nor grab.
fn place_window(window: &WebviewWindow, saved: Option<Position>) {
    if let Some(pos) = saved.and_then(|p| clamp_onto_monitor(window, p)) {
        if let Err(err) = window.set_position(LogicalPosition::new(pos.x, pos.y)) {
            eprintln!("[pixelpal] could not restore position: {err}");
        }
        return;
    }

    let (Ok(Some(monitor)), Ok(size)) = (window.primary_monitor(), window.outer_size()) else {
        return;
    };
    let scale = monitor.scale_factor();
    let screen = monitor.size().to_logical::<f64>(scale);
    let screen_origin = monitor.position().to_logical::<f64>(scale);
    let win = size.to_logical::<f64>(window.scale_factor().unwrap_or(scale));

    let x = screen_origin.x + screen.width - win.width - DEFAULT_MARGIN;
    let y = screen_origin.y + screen.height - win.height - DEFAULT_MARGIN;
    if let Err(err) = window.set_position(LogicalPosition::new(x, y)) {
        eprintln!("[pixelpal] could not place overlay: {err}");
    }
}

/// Finds the monitor a saved position belongs to and pulls the whole window
/// inside it. Returns None when the position belongs to no current monitor —
/// an unplugged external display — so the caller falls back to the default
/// corner instead.
fn clamp_onto_monitor(window: &WebviewWindow, pos: Position) -> Option<Position> {
    let monitors = window.available_monitors().ok()?;
    let win = window
        .outer_size()
        .ok()?
        .to_logical::<f64>(window.scale_factor().unwrap_or(1.0));

    let monitor = monitors.iter().find(|monitor| {
        let scale = monitor.scale_factor();
        let origin = monitor.position().to_logical::<f64>(scale);
        let size = monitor.size().to_logical::<f64>(scale);
        pos.x >= origin.x
            && pos.y >= origin.y
            && pos.x < origin.x + size.width
            && pos.y < origin.y + size.height
    })?;

    let scale = monitor.scale_factor();
    let origin = monitor.position().to_logical::<f64>(scale);
    let size = monitor.size().to_logical::<f64>(scale);
    // max() after min() so a window larger than the screen still starts on it.
    Some(Position {
        x: pos.x.min(origin.x + size.width - win.width).max(origin.x),
        y: pos.y.min(origin.y + size.height - win.height).max(origin.y),
    })
}

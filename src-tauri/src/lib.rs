//! PixelPal — a pixel companion that lives on the macOS desktop and mirrors
//! what Claude Code is doing in your terminal.
//!
//! M1 scope: the transparent always-on-top overlay, the sprite runtime's host
//! window, click-through hit-testing, drag-to-move, and position persistence.

mod bus;
mod hooks;
mod mcp;
mod overlay;
mod state;
mod status;
mod tray;

use overlay::{HitRect, Interaction};
use status::Status;
use state::{PersistedState, Position};

use std::sync::Mutex;

use tauri::{LogicalPosition, Manager, WebviewWindow};
use tauri_plugin_global_shortcut::{Code, Modifiers, Shortcut, ShortcutState};

pub const OVERLAY_LABEL: &str = "overlay";
/// Gap from the screen edges when the pet has never been placed by the user.
const DEFAULT_MARGIN: f64 = 48.0;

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
    let mut guard = app_state.0.lock().map_err(|_| "state lock poisoned".to_string())?;
    guard.position = Some(Position { x, y });
    guard.save().map_err(|err| err.to_string())
}

/// The frontend reports the sprite's opaque bounding box after every paint.
#[tauri::command]
fn set_hit_rect(interaction: tauri::State<'_, Interaction>, x: f64, y: f64, width: f64, height: f64) {
    interaction.set_hit_rect(HitRect { x, y, width, height });
}

#[tauri::command]
fn set_drag(interaction: tauri::State<'_, Interaction>, active: bool) {
    interaction.set_drag_lock(active);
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

pub fn run() {
    let persisted = PersistedState::load();

    // ⌥⌘P summons or hides the pet from anywhere (HANDOFF §6).
    let summon = Shortcut::new(Some(Modifiers::ALT | Modifiers::SUPER), Code::KeyP);

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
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
        .manage(Interaction::default())
        .manage(Status::default())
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

            let saved = app.state::<AppState>().0.lock().ok().and_then(|s| s.position);
            place_window(&window, saved);

            if let Ok(guard) = app.state::<AppState>().0.lock() {
                app.state::<Status>().set_character(guard.character.clone());
            }

            tray::build(app.handle())?;
            bus::spawn(app.handle().clone());
            overlay::spawn_hit_test_loop(app.handle().clone(), OVERLAY_LABEL.to_string());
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
/// off-screen.
fn place_window(window: &WebviewWindow, saved: Option<Position>) {
    if let Some(pos) = saved.filter(|p| is_on_some_monitor(window, *p)) {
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

fn is_on_some_monitor(window: &WebviewWindow, pos: Position) -> bool {
    let Ok(monitors) = window.available_monitors() else { return false };
    monitors.iter().any(|monitor| {
        let scale = monitor.scale_factor();
        let origin = monitor.position().to_logical::<f64>(scale);
        let size = monitor.size().to_logical::<f64>(scale);
        pos.x >= origin.x
            && pos.y >= origin.y
            && pos.x < origin.x + size.width
            && pos.y < origin.y + size.height
    })
}

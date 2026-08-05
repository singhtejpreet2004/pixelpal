//! The menu-bar presence: tray icon, menu, and the events it emits.
//!
//! PixelPal has no dock icon and no app menu, so the tray is the app's only
//! chrome — everything the user can do to the pet without touching the pet
//! itself lives here.
//!
//! The tray icon is the current character's pixel face. Faces are embedded at
//! compile time (`include_bytes!`) rather than loaded from the resource
//! directory, so icon switching cannot fail at runtime over a path lookup.

use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, Wry};

use crate::{hooks, AppState, OVERLAY_LABEL};

/// Menu labels only. `ui/characters.js` remains the source of truth for the
/// companion's voice (hellos, quips, break lines) — Rust never speaks for the
/// pet, it only lists it.
struct MenuCharacter {
    key: &'static str,
    name: &'static str,
    stat: &'static str,
    lvl: usize,
}

const STAT_MAX: usize = 5;

const CHARACTERS: [MenuCharacter; 6] = [
    MenuCharacter {
        key: "suit",
        name: "SUIT GUY",
        stat: "ass licking",
        lvl: 5,
    },
    MenuCharacter {
        key: "thot",
        name: "THOT CHICK",
        stat: "aesthetics",
        lvl: 5,
    },
    MenuCharacter {
        key: "nerd",
        name: "NERD",
        stat: "tech",
        lvl: 4,
    },
    MenuCharacter {
        key: "cat",
        name: "CAT",
        stat: "ignorance",
        lvl: 5,
    },
    MenuCharacter {
        key: "dog",
        name: "DOG",
        stat: "loyalty",
        lvl: 5,
    },
    MenuCharacter {
        key: "desi",
        name: "DESI GIRL",
        stat: "drama",
        lvl: 5,
    },
];

/// W-key cycle order (HANDOVER §5).
const WEAPONS: [(&str, &str); 5] = [
    ("whip", "THE WHIP"),
    ("bat", "THE BAT"),
    ("slipper", "THE SLIPPER"),
    ("gun", "THE GUN"),
    ("nerf", "THE NERF"),
];

const TRAY_FACES: [(&str, &[u8]); 6] = [
    ("suit", include_bytes!("../icons/tray/suit.png")),
    ("thot", include_bytes!("../icons/tray/thot.png")),
    ("nerd", include_bytes!("../icons/tray/nerd.png")),
    ("cat", include_bytes!("../icons/tray/cat.png")),
    ("dog", include_bytes!("../icons/tray/dog.png")),
    ("desi", include_bytes!("../icons/tray/desi.png")),
];

/// The tray menu, kept so state changed from outside the menu — ⌥⌘P, or a
/// character switch — can keep the menu's checkmarks honest. A checkbox that
/// disagrees with the app is worse than no checkbox.
struct TrayMenu(Menu<Wry>);

/// Events the tray pushes to the overlay's WebView.
pub const EVENT_CHARACTER: &str = "pixelpal://character";
pub const EVENT_ARM: &str = "pixelpal://arm";
pub const EVENT_MUTE: &str = "pixelpal://mute";

/// "ass licking ▮▮▮▮▮" — the STRONG SUIT bar from the character-select console.
fn stat_bar(character: &MenuCharacter) -> String {
    let filled = "▮".repeat(character.lvl);
    let empty = "▯".repeat(STAT_MAX.saturating_sub(character.lvl));
    format!("{} · {}{}", character.stat, filled, empty)
}

pub fn face_for(character: &str) -> Option<Image<'static>> {
    let bytes = TRAY_FACES.iter().find(|(key, _)| *key == character)?.1;
    Image::from_bytes(bytes).ok()
}

pub fn build(app: &AppHandle) -> tauri::Result<()> {
    let (character, muted) = {
        let state = app.state::<AppState>();
        let guard = state.0.lock().expect("state lock");
        (guard.character.clone(), guard.sound_muted)
    };

    let show = CheckMenuItem::with_id(app, "show", "Show PixelPal", true, true, None::<&str>)?;

    let character_items: Vec<CheckMenuItem<Wry>> = CHARACTERS
        .iter()
        .map(|entry| {
            CheckMenuItem::with_id(
                app,
                format!("character:{}", entry.key),
                format!("{}  —  {}", entry.name, stat_bar(entry)),
                true,
                entry.key == character,
                None::<&str>,
            )
        })
        .collect::<tauri::Result<_>>()?;
    let character_refs: Vec<&dyn tauri::menu::IsMenuItem<Wry>> = character_items
        .iter()
        .map(|i| i as &dyn tauri::menu::IsMenuItem<Wry>)
        .collect();
    let characters =
        Submenu::with_id_and_items(app, "characters", "Character", true, &character_refs)?;

    let weapon_items: Vec<MenuItem<Wry>> = WEAPONS
        .iter()
        .map(|(key, label)| {
            MenuItem::with_id(app, format!("arm:{key}"), *label, true, None::<&str>)
        })
        .collect::<tauri::Result<_>>()?;
    let weapon_refs: Vec<&dyn tauri::menu::IsMenuItem<Wry>> = weapon_items
        .iter()
        .map(|i| i as &dyn tauri::menu::IsMenuItem<Wry>)
        .collect();
    let weapons = Submenu::with_id_and_items(app, "weapons", "Arm weapon", true, &weapon_refs)?;

    let hook_status = hooks::status();
    let install = MenuItem::with_id(
        app,
        "hooks:install",
        if hook_status.installed {
            "Reinstall hooks"
        } else {
            "Install hooks…"
        },
        true,
        None::<&str>,
    )?;
    let remove = MenuItem::with_id(
        app,
        "hooks:remove",
        "Remove hooks",
        hook_status.installed,
        None::<&str>,
    )?;
    let mcp_item = MenuItem::with_id(
        app,
        "mcp:install",
        "Install MCP server…",
        true,
        None::<&str>,
    )?;
    // Every quest is individually re-runnable from the items above; this replays
    // the whole hiring process, which is the only way to get the tutorial back.
    let onboarding_item = MenuItem::with_id(
        app,
        "onboarding:run",
        "Run the hiring process again…",
        true,
        None::<&str>,
    )?;
    let claude = Submenu::with_id_and_items(
        app,
        "claude",
        "Claude Code",
        true,
        &[
            &install as &dyn tauri::menu::IsMenuItem<Wry>,
            &remove,
            &PredefinedMenuItem::separator(app)?,
            &mcp_item,
            &PredefinedMenuItem::separator(app)?,
            &onboarding_item,
        ],
    )?;

    let mute = CheckMenuItem::with_id(app, "mute", "Mute sound", true, muted, None::<&str>)?;
    let autostart = CheckMenuItem::with_id(
        app,
        "autostart",
        "Launch at login",
        true,
        is_autostart_enabled(app),
        None::<&str>,
    )?;
    let keytap = CheckMenuItem::with_id(
        app,
        "keytap",
        "Keyboard-aware (hop + W quick-draw)",
        true,
        app.state::<crate::keytap::KeyTap>().is_running(),
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, "quit", "Quit PixelPal", true, Some("Cmd+Q"))?;

    let menu = Menu::with_items(
        app,
        &[
            &show,
            &PredefinedMenuItem::separator(app)?,
            &characters,
            &weapons,
            &PredefinedMenuItem::separator(app)?,
            &claude,
            &PredefinedMenuItem::separator(app)?,
            &mute,
            &keytap,
            &autostart,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;

    let mut builder = TrayIconBuilder::with_id("pixelpal")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .tooltip("PixelPal");
    if let Some(icon) = face_for(&character) {
        // Not a template image: the whole point is the character's colours.
        builder = builder.icon(icon).icon_as_template(false);
    }
    builder.build(app)?;

    app.manage(TrayMenu(menu));
    app.on_menu_event(move |app, event| handle_menu_event(app, &event));
    Ok(())
}

/// Ticks or unticks a top-level check item.
fn set_checked(app: &AppHandle, id: &str, checked: bool) {
    let Some(menu) = app.try_state::<TrayMenu>() else {
        return;
    };
    let Some(item) = menu.0.get(id) else { return };
    if let Some(check) = item.as_check_menuitem() {
        let _ = check.set_checked(checked);
    }
}

/// Ticks exactly one item inside a submenu, unticking its siblings.
fn set_checked_in_submenu(app: &AppHandle, submenu_id: &str, selected_id: &str, ids: &[String]) {
    let Some(menu) = app.try_state::<TrayMenu>() else {
        return;
    };
    let Some(kind) = menu.0.get(submenu_id) else {
        return;
    };
    let Some(submenu) = kind.as_submenu() else {
        return;
    };
    for id in ids {
        if let Some(check) = submenu
            .get(id.as_str())
            .and_then(|i| i.as_check_menuitem().cloned())
        {
            let _ = check.set_checked(id == selected_id);
        }
    }
}

fn handle_menu_event(app: &AppHandle, event: &MenuEvent) {
    let id = event.id().as_ref();
    match id {
        "quit" => app.exit(0),
        "show" => toggle_overlay(app),
        "mute" => toggle_mute(app),
        "keytap" => toggle_keytap(app),
        "autostart" => toggle_autostart(app),
        "hooks:install" => install_hooks(app),
        "hooks:remove" => remove_hooks(app),
        "mcp:install" => install_mcp(app),
        "onboarding:run" => run_onboarding(app),
        _ => {
            if let Some(character) = id.strip_prefix("character:") {
                select_character(app, character);
            } else if let Some(weapon) = id.strip_prefix("arm:") {
                let _ = app.emit(EVENT_ARM, weapon);
            }
        }
    }
}

/// ⌥⌘P and the "Show PixelPal" item share this.
pub fn toggle_overlay(app: &AppHandle) {
    let Some(window) = app.get_webview_window(OVERLAY_LABEL) else {
        return;
    };
    let visible = window.is_visible().unwrap_or(false);
    let result = if visible {
        window.hide()
    } else {
        window.show()
    };
    match result {
        Ok(()) => set_checked(app, "show", !visible),
        Err(err) => eprintln!("[pixelpal] could not toggle the overlay: {err}"),
    }
}

pub fn select_character(app: &AppHandle, character: &str) {
    {
        let state = app.state::<AppState>();
        let Ok(mut guard) = state.0.lock() else {
            return;
        };
        guard.character = character.to_string();
        if let Err(err) = guard.save() {
            eprintln!("[pixelpal] could not persist character: {err}");
        }
    }
    if let (Some(tray), Some(icon)) = (app.tray_by_id("pixelpal"), face_for(character)) {
        let _ = tray.set_icon(Some(icon));
    }
    let ids: Vec<String> = CHARACTERS
        .iter()
        .map(|c| format!("character:{}", c.key))
        .collect();
    set_checked_in_submenu(app, "characters", &format!("character:{character}"), &ids);
    let _ = app.emit(EVENT_CHARACTER, character);
}

/// Flashes the menu-bar icon once, at graduation (HANDOFF §7 step 6).
///
/// Implemented by flipping the icon into template mode and back rather than by
/// adding a second set of face assets: a template icon is drawn as a monochrome
/// silhouette tinted by the system, so the character's colours drop out and
/// return, which is exactly the "look up here" blink the step asks for.
pub fn pulse(app: &AppHandle) {
    let Some(tray) = app.tray_by_id("pixelpal") else {
        return;
    };
    let _ = tray.set_icon_as_template(true);

    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(220));
        let _ = app.clone().run_on_main_thread(move || {
            if let Some(tray) = app.tray_by_id("pixelpal") {
                let _ = tray.set_icon_as_template(false);
            }
        });
    });
}

fn toggle_mute(app: &AppHandle) {
    let muted = {
        let state = app.state::<AppState>();
        let Ok(mut guard) = state.0.lock() else {
            return;
        };
        guard.sound_muted = !guard.sound_muted;
        if let Err(err) = guard.save() {
            eprintln!("[pixelpal] could not persist mute: {err}");
        }
        guard.sound_muted
    };
    let _ = app.emit(EVENT_MUTE, muted);
}

/// The key tap watches every keystroke you make, so switching it on is
/// explained before macOS is asked for anything, and the checkbox snaps back if
/// Input Monitoring is not granted.
fn toggle_keytap(app: &AppHandle) {
    let tap = app.state::<crate::keytap::KeyTap>();
    if tap.is_running() {
        tap.stop(app);
        persist_keytap(app, false);
        set_checked(app, "keytap", false);
        return;
    }

    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
    let app = app.clone();
    app.clone()
        .dialog()
        .message(
            "The companion can hop along while you type and quick-draw a weapon when you press \
             W — but only if PixelPal may watch the keyboard system-wide.\n\nIt is listen-only: \
             it reads which key was pressed, never what you wrote, and nothing leaves your \
             machine. macOS will ask you to grant Input Monitoring.",
        )
        .title("Let PixelPal see your keystrokes?")
        .kind(MessageDialogKind::Info)
        .buttons(MessageDialogButtons::OkCancelCustom(
            "Turn on".into(),
            "Not now".into(),
        ))
        .show(move |confirmed| {
            if !confirmed {
                set_checked(&app, "keytap", false);
                return;
            }
            match app.state::<crate::keytap::KeyTap>().start(app.clone()) {
                Ok(()) => {
                    persist_keytap(&app, true);
                    set_checked(&app, "keytap", true);
                }
                Err(err) => {
                    set_checked(&app, "keytap", false);
                    notify(&app, "Input Monitoring needed", &err);
                }
            }
        });
}

/// Replays the hiring process. Nothing is reset first — quests the user already
/// granted simply report themselves as granted, so a replay is a tour rather
/// than a re-interrogation.
fn run_onboarding(app: &AppHandle) {
    if let Err(err) = crate::onboarding::onboarding_open(app.clone()) {
        notify(app, "Could not start the hiring process", &err);
    }
}

fn persist_keytap(app: &AppHandle, enabled: bool) {
    let state = app.state::<AppState>();
    let Ok(mut guard) = state.0.lock() else {
        return;
    };
    guard.keytap_enabled = enabled;
    if let Err(err) = guard.save() {
        eprintln!("[pixelpal] could not persist the key tap setting: {err}");
    }
}

/// Editing ~/.claude/settings.json is the user's file, not ours — so it is
/// always confirmed first, and the dialog names the backup it will take.
fn install_hooks(app: &AppHandle) {
    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
    let app = app.clone();
    app.clone()
        .dialog()
        .message(
            "PixelPal will add its hooks to ~/.claude/settings.json so the companion can react to \
             your Claude Code sessions.\n\nYour existing settings and hooks are kept, and a \
             timestamped backup is written first.",
        )
        .title("Install Claude Code hooks?")
        .kind(MessageDialogKind::Info)
        .buttons(MessageDialogButtons::OkCancelCustom(
            "Install".into(),
            "Cancel".into(),
        ))
        .show(move |confirmed| {
            if !confirmed {
                return;
            }
            match hooks::install() {
                Ok(report) => {
                    set_enabled(&app, "hooks:remove", true);
                    set_text(&app, "hooks:install", "Reinstall hooks");
                    notify(
                        &app,
                        "Hooks installed",
                        &format!(
                            "Backup: {}",
                            report
                                .backup_path
                                .unwrap_or_else(|| "none needed".to_string())
                        ),
                    );
                }
                Err(err) => notify(&app, "Could not install hooks", &err),
            }
        });
}

fn remove_hooks(app: &AppHandle) {
    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
    let app = app.clone();
    app.clone()
        .dialog()
        .message("Remove PixelPal's hooks from ~/.claude/settings.json? Everything else in the file is left alone.")
        .title("Remove Claude Code hooks?")
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom("Remove".into(), "Cancel".into()))
        .show(move |confirmed| {
            if !confirmed {
                return;
            }
            match hooks::uninstall() {
                Ok(()) => {
                    set_enabled(&app, "hooks:remove", false);
                    set_text(&app, "hooks:install", "Install hooks…");
                    notify(&app, "Hooks removed", "PixelPal will stop reacting to Claude Code.");
                }
                Err(err) => notify(&app, "Could not remove hooks", &err),
            }
        });
}

/// Registers the MCP server so Claude can drive the companion deliberately.
/// Confirmed like the hooks: it edits Claude Code's own configuration.
fn install_mcp(app: &AppHandle) {
    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
    let app = app.clone();
    app.clone()
        .dialog()
        .message(
            "PixelPal will register its MCP server with Claude Code, so Claude can speak through \
             the companion, set its mood, and find out when you have hit it.\n\nThis runs \
             `claude mcp add pixelpal` at user scope.",
        )
        .title("Install the MCP server?")
        .kind(MessageDialogKind::Info)
        .buttons(MessageDialogButtons::OkCancelCustom(
            "Install".into(),
            "Cancel".into(),
        ))
        .show(move |confirmed| {
            if !confirmed {
                return;
            }
            match crate::mcp::install() {
                Ok(message) => notify(
                    &app,
                    "MCP server installed",
                    &format!("{message}\n\nRestart your Claude Code session to pick it up."),
                ),
                Err(err) => notify(&app, "Could not install the MCP server", &err),
            }
        });
}

fn notify(app: &AppHandle, title: &str, body: &str) {
    use tauri_plugin_dialog::DialogExt;
    app.dialog().message(body).title(title).blocking_show();
}

fn submenu_item(
    app: &AppHandle,
    submenu_id: &str,
    id: &str,
) -> Option<tauri::menu::MenuItemKind<Wry>> {
    let menu = app.try_state::<TrayMenu>()?;
    menu.0.get(submenu_id)?.as_submenu()?.get(id)
}

fn set_enabled(app: &AppHandle, id: &str, enabled: bool) {
    if let Some(item) = submenu_item(app, "claude", id).and_then(|i| i.as_menuitem().cloned()) {
        let _ = item.set_enabled(enabled);
    }
}

fn set_text(app: &AppHandle, id: &str, text: &str) {
    if let Some(item) = submenu_item(app, "claude", id).and_then(|i| i.as_menuitem().cloned()) {
        let _ = item.set_text(text);
    }
}

fn is_autostart_enabled(app: &AppHandle) -> bool {
    use tauri_plugin_autostart::ManagerExt;
    app.autolaunch().is_enabled().unwrap_or(false)
}

fn toggle_autostart(app: &AppHandle) {
    use tauri_plugin_autostart::ManagerExt;
    let manager = app.autolaunch();
    let result = if manager.is_enabled().unwrap_or(false) {
        manager.disable()
    } else {
        manager.enable()
    };
    if let Err(err) = result {
        eprintln!("[pixelpal] could not change launch-at-login: {err}");
    }
}

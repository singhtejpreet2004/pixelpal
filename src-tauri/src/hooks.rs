//! Installing PixelPal's hooks into `~/.claude/settings.json`.
//!
//! Why hooks and not log-parsing: hooks are Claude Code's supported extension
//! surface; scraping terminal output breaks with every CLI update (HANDOFF §3a).
//!
//! This module edits a file the user owns and did not write, so it is
//! deliberately conservative:
//!
//! * **Back up first**, always, to a timestamped sibling.
//! * **Merge, never replace** — every unrelated setting and every hook the user
//!   installed themselves survives untouched.
//! * **Idempotent** — installing twice leaves exactly one set of PixelPal
//!   entries, identified by the `pixelpal-emit` marker in their command.
//! * **Fully reversible** — `uninstall` removes exactly what `install` added.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{json, Map, Value};

/// Any hook command containing this is ours, and only ours.
const HOOK_MARKER: &str = "pixelpal-emit";
const BINARY_NAME: &str = "pixelpal-emit";
/// Where the shim is installed, per HANDOFF §3b's `~/.pixelpal/bin` convention.
const INSTALL_SUBDIR: &str = ".pixelpal/bin";
const SETTINGS_SUBPATH: &str = ".claude/settings.json";
const EXECUTABLE_MODE: u32 = 0o755;

/// The hook → event map from HANDOFF §3a.
struct HookSpec {
    /// Claude Code hook name.
    event: &'static str,
    /// Tool matcher, where the hook supports one.
    matcher: Option<&'static str>,
    /// The event name handed to `pixelpal-emit`.
    emits: &'static str,
}

const HOOK_SPECS: [HookSpec; 8] = [
    HookSpec {
        event: "SessionStart",
        matcher: None,
        emits: "session_start",
    },
    HookSpec {
        event: "UserPromptSubmit",
        matcher: None,
        emits: "prompt",
    },
    // Only the tools that mean visible work; matching everything would put the
    // pet at its laptop for trivia like Read.
    HookSpec {
        event: "PreToolUse",
        matcher: Some("Bash|Edit|Write"),
        emits: "tool_start",
    },
    HookSpec {
        event: "PostToolUse",
        matcher: None,
        emits: "tool_end",
    },
    HookSpec {
        event: "Stop",
        matcher: None,
        emits: "done",
    },
    HookSpec {
        event: "Notification",
        matcher: None,
        emits: "attention",
    },
    // Claude Code reports failures on their own events, which beats inferring
    // them from a tool result. The stdin sniffing in pixelpal-emit stays as a
    // fallback for builds that do not emit these.
    HookSpec {
        event: "PostToolUseFailure",
        matcher: None,
        emits: "error",
    },
    HookSpec {
        event: "StopFailure",
        matcher: None,
        emits: "error",
    },
];

#[derive(Debug, Clone, Serialize)]
pub struct HookStatus {
    /// True when every one of our hooks is present.
    pub installed: bool,
    /// Absolute path of the installed shim, if it is there.
    pub binary: Option<String>,
    pub settings_path: String,
    /// True when the installed shim differs from the one shipped with the
    /// running app — i.e. the hooks are firing yesterday's binary.
    ///
    /// This is worth surfacing because the failure is completely silent: the
    /// hook command is an absolute path to a *copy* in `~/.pixelpal/bin`, so
    /// rebuilding the workspace changes nothing about what Claude Code
    /// actually runs. Anyone editing `pixelpal-emit` tests the old one and sees
    /// their change do nothing.
    pub stale: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct InstallReport {
    pub settings_path: String,
    pub backup_path: Option<String>,
    pub binary: String,
}

fn home() -> Result<PathBuf, String> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "$HOME is not set".to_string())
}

fn settings_path() -> Result<PathBuf, String> {
    Ok(home()?.join(SETTINGS_SUBPATH))
}

fn installed_binary_path() -> Result<PathBuf, String> {
    Ok(home()?.join(INSTALL_SUBDIR).join(BINARY_NAME))
}

/// Finds the `pixelpal-emit` built alongside the running app.
///
/// In `tauri dev` that is the workspace target directory; in a bundle it is the
/// app's `MacOS` directory. Falling back to the already-installed copy lets a
/// re-install work even if the sibling has been cleaned away.
fn source_binary() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|err| format!("cannot locate PixelPal: {err}"))?;
    if let Some(sibling) = exe.parent().map(|dir| dir.join(BINARY_NAME)) {
        if sibling.is_file() {
            return Ok(sibling);
        }
    }
    let installed = installed_binary_path()?;
    if installed.is_file() {
        return Ok(installed);
    }
    Err(format!(
        "could not find {BINARY_NAME} next to PixelPal — run `cargo build` for the whole workspace"
    ))
}

/// Copies the shim to `~/.pixelpal/bin`, so the hook command is a stable
/// absolute path that survives rebuilds and `cargo clean`.
fn install_binary() -> Result<PathBuf, String> {
    let source = source_binary()?;
    let target = installed_binary_path()?;
    if source == target {
        return Ok(target);
    }
    let dir = target.parent().ok_or("install path has no parent")?;
    fs::create_dir_all(dir).map_err(|err| format!("cannot create {}: {err}", dir.display()))?;
    // Replace rather than overwrite: writing over a running binary fails with
    // ETXTBSY, and the emit shim may be executing right now.
    let _ = fs::remove_file(&target);
    fs::copy(&source, &target)
        .map_err(|err| format!("cannot install {}: {err}", target.display()))?;
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&target, fs::Permissions::from_mode(EXECUTABLE_MODE))
        .map_err(|err| format!("cannot make {} executable: {err}", target.display()))?;
    Ok(target)
}

fn read_settings(path: &Path) -> Result<Map<String, Value>, String> {
    match fs::read_to_string(path) {
        Ok(raw) if raw.trim().is_empty() => Ok(Map::new()),
        Ok(raw) => match serde_json::from_str::<Value>(&raw) {
            Ok(Value::Object(map)) => Ok(map),
            Ok(_) => Err("settings.json is not a JSON object".to_string()),
            // Refuse rather than clobber: a settings file we cannot parse is a
            // file we have no business rewriting.
            Err(err) => Err(format!("settings.json is not valid JSON ({err})")),
        },
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Map::new()),
        Err(err) => Err(format!("cannot read settings.json: {err}")),
    }
}

fn backup(path: &Path) -> Result<Option<PathBuf>, String> {
    if !path.is_file() {
        return Ok(None);
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let target = path.with_extension(format!("json.pixelpal-backup-{stamp}"));
    fs::copy(path, &target).map_err(|err| format!("cannot back up settings.json: {err}"))?;
    Ok(Some(target))
}

/// True when this hook entry was installed by PixelPal.
fn is_ours(entry: &Value) -> bool {
    entry["hooks"]
        .as_array()
        .map(|hooks| {
            hooks.iter().any(|hook| {
                hook["command"]
                    .as_str()
                    .is_some_and(|cmd| cmd.contains(HOOK_MARKER))
            })
        })
        .unwrap_or(false)
}

/// Drops every PixelPal entry from one hook event, leaving the user's alone.
fn prune(hooks: &mut Map<String, Value>, event: &str) {
    let Some(Value::Array(entries)) = hooks.get_mut(event) else {
        return;
    };
    entries.retain(|entry| !is_ours(entry));
    if entries.is_empty() {
        hooks.remove(event);
    }
}

fn entry_for(spec: &HookSpec, binary: &Path) -> Value {
    let command = format!("\"{}\" {}", binary.display(), spec.emits);
    // `async` lets Claude Code fire the hook without waiting for it. The shim is
    // already fire-and-forget and costs under a millisecond, but a companion
    // should contribute exactly zero latency to someone's session.
    let mut entry = json!({
        "hooks": [{ "type": "command", "command": command, "async": true }]
    });
    if let Some(matcher) = spec.matcher {
        entry["matcher"] = Value::String(matcher.to_string());
    }
    entry
}

fn write_settings(path: &Path, settings: &Map<String, Value>) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|err| format!("cannot create {}: {err}", dir.display()))?;
    }
    let body = serde_json::to_string_pretty(&Value::Object(settings.clone()))
        .map_err(|err| format!("cannot serialise settings.json: {err}"))?;
    let tmp = path.with_extension("json.pixelpal-tmp");
    fs::write(&tmp, body).map_err(|err| format!("cannot write settings.json: {err}"))?;
    fs::rename(&tmp, path).map_err(|err| format!("cannot replace settings.json: {err}"))
}

/// Merges PixelPal's hook entries into a settings object, in place.
///
/// Pure and total: this is where all the care lives, so it is what the tests
/// exercise. Pruning before inserting is what makes installing twice a no-op.
fn apply_hooks(settings: &mut Map<String, Value>, binary: &Path) -> Result<(), String> {
    let mut hooks = match settings.remove("hooks") {
        Some(Value::Object(map)) => map,
        Some(_) => {
            return Err("settings.json has a \"hooks\" key that is not an object".to_string())
        }
        None => Map::new(),
    };

    for spec in &HOOK_SPECS {
        prune(&mut hooks, spec.event);
        hooks
            .entry(spec.event.to_string())
            .or_insert_with(|| Value::Array(Vec::new()))
            .as_array_mut()
            .expect("just inserted an array")
            .push(entry_for(spec, binary));
    }

    settings.insert("hooks".to_string(), Value::Object(hooks));
    Ok(())
}

/// Removes PixelPal's hook entries, in place, leaving everything else alone.
fn strip_hooks(settings: &mut Map<String, Value>) {
    let Some(Value::Object(mut hooks)) = settings.remove("hooks") else {
        return;
    };
    for spec in &HOOK_SPECS {
        prune(&mut hooks, spec.event);
    }
    if !hooks.is_empty() {
        settings.insert("hooks".to_string(), Value::Object(hooks));
    }
}

/// Installs the shim and merges PixelPal's hook entries. Safe to run repeatedly.
pub fn install() -> Result<InstallReport, String> {
    let binary = install_binary()?;
    let path = settings_path()?;
    let mut settings = read_settings(&path)?;
    let backup_path = backup(&path)?;
    apply_hooks(&mut settings, &binary)?;
    write_settings(&path, &settings)?;

    Ok(InstallReport {
        settings_path: path.display().to_string(),
        backup_path: backup_path.map(|p| p.display().to_string()),
        binary: binary.display().to_string(),
    })
}

/// Removes every PixelPal hook entry, leaving the rest of settings.json intact.
pub fn uninstall() -> Result<(), String> {
    let path = settings_path()?;
    let mut settings = read_settings(&path)?;
    if !settings.contains_key("hooks") {
        return Ok(());
    }
    backup(&path)?;
    strip_hooks(&mut settings);
    write_settings(&path, &settings)
}

pub fn status() -> HookStatus {
    let path = settings_path().unwrap_or_default();
    let installed = read_settings(&path)
        .ok()
        .and_then(|settings| settings.get("hooks").cloned())
        .and_then(|hooks| hooks.as_object().cloned())
        .map(|hooks| {
            HOOK_SPECS.iter().all(|spec| {
                hooks
                    .get(spec.event)
                    .and_then(Value::as_array)
                    .is_some_and(|entries| entries.iter().any(is_ours))
            })
        })
        .unwrap_or(false);

    let binary = installed_binary_path().ok().filter(|p| p.is_file());
    let stale = binary.as_deref().is_some_and(shim_is_stale);
    HookStatus {
        installed,
        binary: binary.map(|p| p.display().to_string()),
        settings_path: path.display().to_string(),
        stale,
    }
}

/// Whether the installed shim differs from the one built alongside this app.
///
/// Compared by bytes rather than by timestamp: a rebuild that produces an
/// identical binary is not stale, and copying preserves neither mtime nor any
/// other useful marker. The shim is ~1 MB and this runs only when someone opens
/// the info console or the tray, so the read is free in practice.
///
/// Unknowable cases answer "not stale". A missing sibling binary is the normal
/// state for an installed `.app` whose shim lives elsewhere, and crying stale
/// at every launch would train people to ignore the warning.
fn shim_is_stale(installed: &Path) -> bool {
    let Ok(source) = source_binary() else {
        return false;
    };
    if source == installed {
        return false;
    }
    let (Ok(a), Ok(b)) = (std::fs::read(&source), std::fs::read(installed)) else {
        return false;
    };
    a != b
}

#[cfg(test)]
mod tests {
    use super::*;

    fn binary() -> PathBuf {
        PathBuf::from("/Users/someone/.pixelpal/bin/pixelpal-emit")
    }

    fn installed(settings: &Map<String, Value>) -> &Map<String, Value> {
        settings["hooks"].as_object().expect("hooks object")
    }

    fn ours_in(settings: &Map<String, Value>, event: &str) -> usize {
        installed(settings)
            .get(event)
            .and_then(Value::as_array)
            .map(|entries| entries.iter().filter(|e| is_ours(e)).count())
            .unwrap_or(0)
    }

    #[test]
    fn installs_every_hook_from_the_handoff() {
        let mut settings = Map::new();
        apply_hooks(&mut settings, &binary()).unwrap();
        for spec in &HOOK_SPECS {
            assert_eq!(ours_in(&settings, spec.event), 1, "{} missing", spec.event);
        }
    }

    #[test]
    fn hooks_are_async_so_they_never_block_a_session() {
        let mut settings = Map::new();
        apply_hooks(&mut settings, &binary()).unwrap();
        for spec in &HOOK_SPECS {
            let entry = &installed(&settings)[spec.event][0];
            assert_eq!(entry["hooks"][0]["async"], true, "{} blocks", spec.event);
        }
    }

    #[test]
    fn failures_map_to_the_error_event() {
        let mut settings = Map::new();
        apply_hooks(&mut settings, &binary()).unwrap();
        for event in ["PostToolUseFailure", "StopFailure"] {
            let command = installed(&settings)[event][0]["hooks"][0]["command"]
                .as_str()
                .unwrap()
                .to_string();
            assert!(command.ends_with(" error"), "{event} -> {command}");
        }
    }

    #[test]
    fn pre_tool_use_only_matches_working_tools() {
        let mut settings = Map::new();
        apply_hooks(&mut settings, &binary()).unwrap();
        let entry = &installed(&settings)["PreToolUse"][0];
        assert_eq!(entry["matcher"], "Bash|Edit|Write");
        // Hooks without a matcher must not grow a null one.
        assert!(installed(&settings)["Stop"][0].get("matcher").is_none());
    }

    #[test]
    fn installing_twice_leaves_one_copy() {
        let mut settings = Map::new();
        apply_hooks(&mut settings, &binary()).unwrap();
        apply_hooks(&mut settings, &binary()).unwrap();
        apply_hooks(&mut settings, &binary()).unwrap();
        for spec in &HOOK_SPECS {
            assert_eq!(
                ours_in(&settings, spec.event),
                1,
                "{} duplicated",
                spec.event
            );
        }
    }

    #[test]
    fn keeps_unrelated_settings_and_hooks() {
        let mut settings: Map<String, Value> = serde_json::from_str(
            r#"{
                "model": "opus",
                "hooks": {
                    "Stop": [{"hooks": [{"type": "command", "command": "say done"}]}],
                    "SessionEnd": [{"hooks": [{"type": "command", "command": "cleanup.sh"}]}]
                }
            }"#,
        )
        .unwrap();

        apply_hooks(&mut settings, &binary()).unwrap();

        assert_eq!(settings["model"], "opus");
        // The user's Stop hook survives alongside ours.
        let stop = installed(&settings)["Stop"].as_array().unwrap();
        assert_eq!(stop.len(), 2);
        assert!(stop.iter().any(|e| e["hooks"][0]["command"] == "say done"));
        // An event we never touch is left exactly as it was.
        assert_eq!(
            installed(&settings)["SessionEnd"][0]["hooks"][0]["command"],
            "cleanup.sh"
        );
    }

    #[test]
    fn uninstall_removes_only_ours() {
        let mut settings: Map<String, Value> = serde_json::from_str(
            r#"{"hooks": {"Stop": [{"hooks": [{"type": "command", "command": "say done"}]}]}}"#,
        )
        .unwrap();

        apply_hooks(&mut settings, &binary()).unwrap();
        strip_hooks(&mut settings);

        let stop = installed(&settings)["Stop"].as_array().unwrap();
        assert_eq!(stop.len(), 1);
        assert_eq!(stop[0]["hooks"][0]["command"], "say done");
        for spec in &HOOK_SPECS {
            assert_eq!(
                ours_in(&settings, spec.event),
                0,
                "{} left behind",
                spec.event
            );
        }
    }

    #[test]
    fn uninstall_drops_the_hooks_key_when_nothing_is_left() {
        let mut settings = Map::new();
        settings.insert("model".into(), Value::String("opus".into()));
        apply_hooks(&mut settings, &binary()).unwrap();
        strip_hooks(&mut settings);
        assert!(!settings.contains_key("hooks"));
        assert_eq!(settings["model"], "opus");
    }

    #[test]
    fn refuses_a_hooks_key_that_is_not_an_object() {
        let mut settings: Map<String, Value> =
            serde_json::from_str(r#"{"hooks": "nope"}"#).unwrap();
        assert!(apply_hooks(&mut settings, &binary()).is_err());
    }
}

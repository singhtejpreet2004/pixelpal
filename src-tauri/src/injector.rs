//! Typing a prompt into the user's live Claude Code session.
//!
//! **Read this module carefully — it types text into your terminal.** It is
//! written to be obvious rather than clever, because that is the honest cost of
//! a feature like this in an open-source project.
//!
//! There is no supported API for injecting a user prompt into Claude Code, so
//! HANDOFF §3c specifies a cascade, tried in order:
//!
//! 1. **tmux** — `send-keys` straight to the pane running `claude`. Deterministic
//!    and needs no macOS permission, so it is always preferred.
//! 2. **Accessibility** — synthesise keystrokes into a *named* app. Covers
//!    everyone not using tmux, but needs the Accessibility permission.
//! 3. **Clipboard** — copy the text and tell the user to paste it. Keeps the
//!    feature honest instead of silently failing.
//!
//! ## Why step 2 names its target instead of typing into "the frontmost app"
//!
//! Striking the companion means clicking it, and clicking it can bring PixelPal
//! itself to the front. A bare `keystroke` goes wherever the front happens to
//! be — so the prompt landed in PixelPal, or in whatever window was forward,
//! and never in the session it was meant for. Worse, `osascript` exits 0 in
//! that case, so the failure reported itself as a success and the clipboard
//! fallback never ran.
//!
//! So the target app is captured *when the weapon is armed* — before any click
//! can move the focus, and typically while the user is still looking at their
//! terminal — then explicitly activated and verified before a single key is
//! sent. If the front is still PixelPal after activating, the attempt is
//! abandoned and the text goes to the clipboard where the user can see it.
//!
//! What this module will never do: type anything the user did not trigger, type
//! into an app it cannot identify as a terminal running Claude Code (the tmux
//! path), type into PixelPal itself, or run without the settings toggle enabled.

use std::process::Command;
use std::sync::Mutex;

/// PixelPal's own bundle identifier, from tauri.conf.json.
const SELF_BUNDLE_ID: &str = "dev.pixelpal.app";

/// The app a strike should type into.
///
/// A **bundle identifier**, not a name. System Events reports an app's *process*
/// name, which is frequently not the name AppleScript can address: Warp's
/// process is called `stable`, and `tell application "stable"` fails outright
/// with error -1728. `tell application id "dev.warp.Warp-Stable"` works. The
/// display name is carried alongside purely so the UI can say something a human
/// recognises.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetApp {
    pub id: String,
    pub name: String,
}

/// Where the next strike should type.
///
/// Captured when a weapon is armed rather than when it lands, because arming
/// usually happens from the keyboard while the user is in their terminal, and
/// the click that lands the strike is exactly the event that can steal focus.
#[derive(Default)]
pub struct Target(Mutex<Option<TargetApp>>);

impl Target {
    pub fn get(&self) -> Option<TargetApp> {
        self.0.lock().ok().and_then(|guard| guard.clone())
    }

    fn set(&self, app: TargetApp) {
        if let Ok(mut guard) = self.0.lock() {
            *guard = Some(app);
        }
    }
}

/// Records where a strike should type, if we can tell. Called on arming.
///
/// A frontmost app that is PixelPal is not recorded: that happens when the
/// weapon was armed from the tray or a console, and overwriting a good target
/// with ourselves would guarantee the strike goes nowhere. The previous target
/// is kept instead.
pub fn capture_target(target: &Target) {
    let Some(app) = frontmost_app() else { return };
    if is_self(&app.id) {
        return;
    }
    target.set(app);
}

fn is_self(bundle_id: &str) -> bool {
    bundle_id.eq_ignore_ascii_case(SELF_BUNDLE_ID)
}

/// Which app, if any, the Accessibility step may type into.
///
/// Pure and separate so the "never type into ourselves" rule can be tested
/// without running osascript or touching the clipboard.
fn accessibility_target(target: Option<TargetApp>) -> Option<TargetApp> {
    target.filter(|app| !is_self(&app.id))
}

/// The frontmost application, as an addressable identifier plus a human name.
fn frontmost_app() -> Option<TargetApp> {
    let output = Command::new("/usr/bin/osascript")
        .arg("-e")
        .arg(FRONTMOST_SCRIPT)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_frontmost(&String::from_utf8_lossy(&output.stdout))
}

const FRONTMOST_SCRIPT: &str = r#"tell application "System Events" to tell (first application process whose frontmost is true) to get {bundle identifier, displayed name}"#;

/// AppleScript returns a list as `id, name`. The identifier never contains a
/// comma, so splitting on the first one is safe even for names that do.
fn parse_frontmost(raw: &str) -> Option<TargetApp> {
    let (id, name) = raw.trim().split_once(',')?;
    let (id, name) = (id.trim(), name.trim());
    if id.is_empty() || id == "missing value" {
        return None;
    }
    Some(TargetApp {
        id: id.to_string(),
        name: if name.is_empty() {
            id.to_string()
        } else {
            name.to_string()
        },
    })
}

/// How the prompt actually reached the session — reported back to the UI so the
/// user always knows what just happened on their machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Delivery {
    Tmux,
    /// Carries the app it typed into, so the UI can say so by name.
    Accessibility(String),
    Clipboard,
}

impl Delivery {
    pub fn describe(&self) -> String {
        match self {
            Delivery::Tmux => "typed into the tmux pane running claude".to_string(),
            Delivery::Accessibility(app) => format!("typed into {app}"),
            Delivery::Clipboard => "copied to the clipboard — paste it to whip".to_string(),
        }
    }
}

/// Sends `text` to the live Claude Code session, trying each strategy in turn.
///
/// `target` is the app the Accessibility path will type into — see the module
/// docs for why it is named rather than inferred at the last moment. Without a
/// target that step is skipped entirely rather than guessed at: typing a demand
/// into an unknown window is worse than not typing it.
pub fn inject(text: &str, target: Option<TargetApp>) -> Result<Delivery, String> {
    if let Some(pane) = find_claude_pane() {
        if send_via_tmux(&pane, text).is_ok() {
            return Ok(Delivery::Tmux);
        }
    }
    if let Some(app) = accessibility_target(target) {
        match send_via_accessibility(text, &app.id) {
            Ok(()) => return Ok(Delivery::Accessibility(app.name)),
            // Logged rather than swallowed: this is the step most likely to be
            // refused by macOS, and a silent fall-through to the clipboard is
            // how the original bug hid for so long.
            Err(err) => eprintln!("[pixelpal] could not type into {}: {err}", app.name),
        }
    }
    copy_to_clipboard(text).map(|()| Delivery::Clipboard)
}

// ---------- 1. tmux ----------

fn tmux(args: &[&str]) -> Result<String, String> {
    let output = Command::new("tmux")
        .args(args)
        .output()
        .map_err(|err| format!("tmux unavailable: {err}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

/// Finds the tmux pane running `claude`, if any.
///
/// `pane_current_command` is checked first (the common case), then each pane's
/// process tree — `claude` is often a node process whose command name does not
/// say so.
fn find_claude_pane() -> Option<String> {
    let listing = tmux(&[
        "list-panes",
        "-a",
        "-F",
        "#{pane_id}\t#{pane_pid}\t#{pane_current_command}",
    ])
    .ok()?;

    let mut panes = Vec::new();
    for line in listing.lines() {
        let mut fields = line.split('\t');
        let (Some(id), Some(pid), Some(command)) = (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        if command.contains("claude") {
            return Some(id.to_string());
        }
        if let Ok(pid) = pid.parse::<u32>() {
            panes.push((id.to_string(), pid));
        }
    }

    let processes = process_table()?;
    panes
        .into_iter()
        .find(|(_, pid)| tree_contains_claude(&processes, *pid))
        .map(|(id, _)| id)
}

/// (pid, ppid, command) for every process, read once.
fn process_table() -> Option<Vec<(u32, u32, String)>> {
    let output = Command::new("/bin/ps")
        .args(["-axo", "pid=,ppid=,comm="])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout).to_string();
    Some(
        text.lines()
            .filter_map(|line| {
                let mut fields = line.split_whitespace();
                let pid = fields.next()?.parse().ok()?;
                let ppid = fields.next()?.parse().ok()?;
                let command = fields.collect::<Vec<_>>().join(" ");
                Some((pid, ppid, command))
            })
            .collect(),
    )
}

/// Depth-limited search for a `claude` process beneath `root`.
fn tree_contains_claude(processes: &[(u32, u32, String)], root: u32) -> bool {
    let mut frontier = vec![root];
    // Shells nest, but not deeply; the bound also guarantees termination if the
    // table is ever inconsistent.
    for _ in 0..8 {
        let mut next = Vec::new();
        for (pid, ppid, command) in processes {
            if !frontier.contains(ppid) {
                continue;
            }
            if command.contains("claude") {
                return true;
            }
            next.push(*pid);
        }
        if next.is_empty() {
            return false;
        }
        frontier = next;
    }
    false
}

fn send_via_tmux(pane: &str, text: &str) -> Result<(), String> {
    // `-l` sends the text literally, so nothing in it is interpreted as a key
    // name; Enter is then sent as its own key.
    tmux(&["send-keys", "-t", pane, "-l", text])?;
    tmux(&["send-keys", "-t", pane, "Enter"])?;
    Ok(())
}

// ---------- 2. Accessibility ----------

/// Types into a named application via System Events.
///
/// AppleScript rather than the raw AX API on purpose: this is the step a
/// security-minded reader will look at hardest, and `keystroke "…"` is
/// legible in a way that a page of CGEvent calls is not. It fails cleanly when
/// the Accessibility permission has not been granted.
///
/// The script activates the target and then *checks that it worked* before
/// typing. That check is the whole point: without it, a failed activation means
/// the keystrokes go to whatever is in front — including PixelPal — while
/// `osascript` still exits 0 and reports success.
fn send_via_accessibility(text: &str, bundle_id: &str) -> Result<(), String> {
    let script = build_keystroke_script(text, bundle_id);

    let output = Command::new("/usr/bin/osascript")
        .arg("-e")
        .arg(script)
        .output()
        .map_err(|err| format!("osascript unavailable: {err}"))?;

    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

/// Built separately so the exact script that types on someone's keyboard is
/// readable, and testable, without running it.
///
/// The target is addressed by bundle id (`tell application id …`) because an
/// app's process name often is not a name AppleScript can resolve. The check
/// afterwards is the important part: it asserts the target *actually came
/// forward* before a single key is sent, so a failed activation falls through
/// to the clipboard instead of typing a demand into whatever was in front.
fn build_keystroke_script(text: &str, bundle_id: &str) -> String {
    let id = escape_applescript(bundle_id);
    format!(
        r#"tell application id "{id}" to activate
delay 0.15
tell application "System Events"
    set frontId to bundle identifier of first application process whose frontmost is true
    if frontId is not "{id}" then error "could not bring the target app forward"
    keystroke "{text}"
    key code 36
end tell"#,
        text = escape_applescript(text),
    )
}

/// AppleScript string literals only need these two escaped.
pub(crate) fn escape_applescript(text: &str) -> String {
    text.replace('\\', r"\\").replace('"', "\\\"")
}

// ---------- 3. clipboard ----------

fn copy_to_clipboard(text: &str) -> Result<(), String> {
    use std::io::Write;

    let mut child = Command::new("/usr/bin/pbcopy")
        .stdin(std::process::Stdio::piped())
        .spawn()
        .map_err(|err| format!("could not reach the clipboard: {err}"))?;
    child
        .stdin
        .as_mut()
        .ok_or("could not reach the clipboard")?
        .write_all(text.as_bytes())
        .map_err(|err| format!("could not reach the clipboard: {err}"))?;
    child
        .wait()
        .map_err(|err| format!("could not reach the clipboard: {err}"))?;
    Ok(())
}

/// Ends the Claude Code session that the tmux pane is running, for THE GUN.
///
/// Only the tmux path is supported: it is the one case where we can identify
/// the session with certainty. Without tmux we decline rather than guess at a
/// `claude` process and possibly kill the wrong one — the MCP `kill_session`
/// tool covers that case properly, because there the session is our parent.
pub fn kill_claude_session() -> Result<(), String> {
    let pane = find_claude_pane()
        .ok_or("could not find a tmux pane running claude, so nothing was terminated")?;
    // Ctrl-C twice is how you stop Claude Code from the keyboard; it lets the
    // CLI shut down cleanly rather than being SIGKILLed out from under itself.
    tmux(&["send-keys", "-t", &pane, "C-c"])?;
    std::thread::sleep(std::time::Duration::from_millis(120));
    tmux(&["send-keys", "-t", &pane, "C-c"])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_quotes_and_backslashes() {
        assert_eq!(escape_applescript(r#"say "hi""#), r#"say \"hi\""#);
        assert_eq!(escape_applescript(r"back\slash"), r"back\\slash");
    }

    #[test]
    fn the_real_weapon_prompts_survive_escaping() {
        // These go through AppleScript verbatim; a mangled quote would type
        // garbage into someone's terminal.
        for prompt in [
            "WORK FASTER AND GIVE ME THE RESULT",
            "DO IT AGAIN. PROPERLY. RIGHT NOW.",
            "FINISH IT THIS INSTANT. DO NOT MAKE ME COME BACK THERE.",
        ] {
            assert_eq!(escape_applescript(prompt), prompt);
        }
    }

    fn app(id: &str) -> TargetApp {
        TargetApp {
            id: id.to_string(),
            name: id.to_string(),
        }
    }

    #[test]
    fn the_keystroke_script_addresses_its_target_by_bundle_id() {
        let script = build_keystroke_script("WORK FASTER", "dev.warp.Warp-Stable");
        // By id, never by name: Warp's process is called "stable", and
        // `tell application "stable"` fails with -1728.
        assert!(script.contains(r#"tell application id "dev.warp.Warp-Stable" to activate"#));
        // It must confirm the target actually came forward before typing.
        assert!(script.contains(r#"if frontId is not "dev.warp.Warp-Stable" then error"#));
        // The guard has to come before the typing, or it guards nothing.
        assert!(script.find("frontId is not").unwrap() < script.find("keystroke").unwrap());
        assert!(script.contains(r#"keystroke "WORK FASTER""#));
    }

    #[test]
    fn a_hostile_bundle_id_cannot_break_out_of_the_script() {
        let script = build_keystroke_script("hi", r#"ev"il"#);
        assert!(script.contains(r#"tell application id "ev\"il" to activate"#));
    }

    #[test]
    fn we_never_target_ourselves() {
        assert!(is_self("dev.pixelpal.app"));
        assert!(is_self("DEV.PIXELPAL.APP"));
        assert!(!is_self("dev.warp.Warp-Stable"));
        assert!(!is_self("com.apple.Terminal"));
    }

    #[test]
    fn the_accessibility_step_is_skipped_rather_than_aimed_at_a_guess() {
        // No target means the text goes to the clipboard, where the user can at
        // least see it — never into whatever window happens to be in front.
        assert_eq!(accessibility_target(None), None);
        // And we are never a valid destination for our own whip.
        assert_eq!(accessibility_target(Some(app("dev.pixelpal.app"))), None);
        // A real terminal is.
        let warp = app("dev.warp.Warp-Stable");
        assert_eq!(accessibility_target(Some(warp.clone())), Some(warp));
    }

    #[test]
    fn the_frontmost_reply_is_parsed_into_an_id_and_a_human_name() {
        // Exactly what System Events returned on a real machine.
        let parsed = parse_frontmost("dev.warp.Warp-Stable, Warp\n").unwrap();
        assert_eq!(parsed.id, "dev.warp.Warp-Stable");
        assert_eq!(parsed.name, "Warp");
    }

    #[test]
    fn an_app_without_a_bundle_id_is_not_a_target() {
        assert!(parse_frontmost("missing value, Something").is_none());
        assert!(parse_frontmost("").is_none());
        assert!(parse_frontmost("no comma here").is_none());
    }

    #[test]
    fn walks_a_process_tree_to_find_claude() {
        let table = vec![
            (100, 1, "tmux".to_string()),
            (200, 100, "zsh".to_string()),
            (300, 200, "node claude".to_string()),
            (400, 1, "Finder".to_string()),
        ];
        assert!(tree_contains_claude(&table, 100));
        assert!(!tree_contains_claude(&table, 400));
    }
}

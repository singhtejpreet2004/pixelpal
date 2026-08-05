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
//! 2. **Accessibility** — synthesise keystrokes into the frontmost app. Covers
//!    everyone not using tmux, but needs the Accessibility permission.
//! 3. **Clipboard** — copy the text and tell the user to paste it. Keeps the
//!    feature honest instead of silently failing.
//!
//! What this module will never do: type anything the user did not trigger, type
//! into an app it cannot identify as a terminal running Claude Code (the tmux
//! path), or run without the settings toggle enabled.

use std::process::Command;

/// How the prompt actually reached the session — reported back to the UI so the
/// user always knows what just happened on their machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    Tmux,
    Accessibility,
    Clipboard,
}

impl Delivery {
    pub fn describe(self) -> &'static str {
        match self {
            Delivery::Tmux => "typed into the tmux pane running claude",
            Delivery::Accessibility => "typed into the frontmost terminal",
            Delivery::Clipboard => "copied to the clipboard — paste it to whip",
        }
    }
}

/// Sends `text` to the live Claude Code session, trying each strategy in turn.
pub fn inject(text: &str) -> Result<Delivery, String> {
    if let Some(pane) = find_claude_pane() {
        if send_via_tmux(&pane, text).is_ok() {
            return Ok(Delivery::Tmux);
        }
    }
    if send_via_accessibility(text).is_ok() {
        return Ok(Delivery::Accessibility);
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
    let listing = tmux(&["list-panes", "-a", "-F", "#{pane_id}\t#{pane_pid}\t#{pane_current_command}"]).ok()?;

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
    let output = Command::new("/bin/ps").args(["-axo", "pid=,ppid=,comm="]).output().ok()?;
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

/// Types into the frontmost application via System Events.
///
/// AppleScript rather than the raw AX API on purpose: this is the step a
/// security-minded reader will look at hardest, and `keystroke "…"` is
/// legible in a way that a page of CGEvent calls is not. It fails cleanly when
/// the Accessibility permission has not been granted.
fn send_via_accessibility(text: &str) -> Result<(), String> {
    let script = format!(
        r#"tell application "System Events"
    keystroke "{}"
    key code 36
end tell"#,
        escape_applescript(text)
    );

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
    child.wait().map_err(|err| format!("could not reach the clipboard: {err}"))?;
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

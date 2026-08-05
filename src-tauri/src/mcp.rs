//! Registering the MCP server with Claude Code.
//!
//! HANDOFF §3b: `claude mcp add pixelpal ~/.pixelpal/bin/pixelpal-mcp`. We shell
//! out to the `claude` CLI rather than editing its config directly — the CLI
//! owns that file's shape, and hand-editing it would be exactly the brittleness
//! we avoided by using hooks instead of log-parsing.

use std::path::PathBuf;
use std::process::Command;

const BINARY_NAME: &str = "pixelpal-mcp";
const INSTALL_SUBDIR: &str = ".pixelpal/bin";
const SERVER_NAME: &str = "pixelpal";
const EXECUTABLE_MODE: u32 = 0o755;

fn home() -> Result<PathBuf, String> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "$HOME is not set".to_string())
}

fn installed_path() -> Result<PathBuf, String> {
    Ok(home()?.join(INSTALL_SUBDIR).join(BINARY_NAME))
}

/// Copies the MCP binary next to the hook shim, so Claude Code's registered
/// command is a stable absolute path that survives rebuilds.
fn install_binary() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|err| format!("cannot locate PixelPal: {err}"))?;
    let source = exe
        .parent()
        .map(|dir| dir.join(BINARY_NAME))
        .filter(|path| path.is_file())
        .ok_or_else(|| {
            format!("could not find {BINARY_NAME} next to PixelPal — build the whole workspace")
        })?;

    let target = installed_path()?;
    let dir = target.parent().ok_or("install path has no parent")?;
    std::fs::create_dir_all(dir)
        .map_err(|err| format!("cannot create {}: {err}", dir.display()))?;
    // Replacing rather than overwriting: an MCP server may be running right now,
    // and writing over a live binary fails with ETXTBSY.
    let _ = std::fs::remove_file(&target);
    std::fs::copy(&source, &target)
        .map_err(|err| format!("cannot install {}: {err}", target.display()))?;
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&target, std::fs::Permissions::from_mode(EXECUTABLE_MODE))
        .map_err(|err| format!("cannot make {} executable: {err}", target.display()))?;
    Ok(target)
}

/// A GUI app's PATH does not include the usual shell locations, so a bare
/// `claude` would not be found when PixelPal is launched from Finder.
pub(crate) fn claude_binary() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(home) = home() {
        candidates.push(home.join(".local/bin/claude"));
        candidates.push(home.join(".claude/local/claude"));
        candidates.push(home.join(".bun/bin/claude"));
    }
    candidates.push(PathBuf::from("/opt/homebrew/bin/claude"));
    candidates.push(PathBuf::from("/usr/local/bin/claude"));
    candidates.into_iter().find(|path| path.is_file())
}

/// Registers (or re-registers) the server with Claude Code at user scope.
pub fn install() -> Result<String, String> {
    let binary = install_binary()?;
    let claude = claude_binary()
        .ok_or("could not find the `claude` CLI. Install Claude Code, then try again.")?;

    // Re-registering is the normal case (a rebuild changes nothing about the
    // path, but the user may be repairing a broken entry), and `mcp add` errors
    // if the name is taken — so clear it first and ignore the result.
    let _ = Command::new(&claude)
        .args(["mcp", "remove", SERVER_NAME, "--scope", "user"])
        .output();

    let output = Command::new(&claude)
        .args(["mcp", "add", SERVER_NAME, "--scope", "user"])
        .arg(&binary)
        .output()
        .map_err(|err| format!("could not run the claude CLI: {err}"))?;

    if output.status.success() {
        Ok(format!("Registered {SERVER_NAME} → {}", binary.display()))
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let detail = if stderr.trim().is_empty() {
            stdout
        } else {
            stderr
        };
        Err(format!("claude mcp add failed: {}", detail.trim()))
    }
}

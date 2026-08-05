//! Persisted overlay state.
//!
//! The path `~/Library/Application Support/PixelPal/state.json` is fixed by the
//! build brief (HANDOFF §6), so it is derived from `$HOME` rather than from
//! Tauri's identifier-derived app-data directory — otherwise the folder would be
//! named after the bundle identifier and the documented path would be a lie.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::PathBuf;

const APP_SUPPORT_SUBDIR: &str = "Library/Application Support/PixelPal";
const STATE_FILE: &str = "state.json";
const DEFAULT_CHARACTER: &str = "nerd";

/// Overlay position in logical (unscaled) screen pixels.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Position {
    pub x: f64,
    pub y: f64,
}

/// Everything PixelPal remembers between launches.
///
/// `#[serde(default)]` on the struct means a state file written by an older
/// build — missing fields added by a later milestone — still loads cleanly
/// instead of resetting the user's companion.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PersistedState {
    pub character: String,
    pub position: Option<Position>,
    pub sound_muted: bool,
    /// The whip actually types into your session. On by default (it is the
    /// whole joke), but always switchable off.
    pub injection_enabled: bool,
    /// Set once the user has agreed to the first strike. Until then, striking
    /// asks before it types anything anywhere.
    pub injection_confirmed: bool,
    /// The system-wide key tap: bare W quick-draws, and every keystroke makes
    /// the pet hop. Off until asked for — it needs Input Monitoring, and a
    /// keyboard-aware pet has to be opt-in (HANDOFF §3a).
    pub keytap_enabled: bool,
    /// Set once the hiring process has been completed or skipped. False on a
    /// fresh install, which is what makes onboarding run exactly once; the tray
    /// can put it back to false to replay the whole thing.
    pub onboarded: bool,
    /// How many prompts you have sent while the pet was watching. The 100th
    /// throws a party (HANDOFF §8), which only works if the count outlives a
    /// relaunch.
    pub prompt_count: u32,
    /// Day number (days since the Unix epoch, local time) of the last cat
    /// cameo. Stored as a day rather than a timestamp because the rule is "once
    /// a day", not "once every 24 hours" — a day that starts at midnight is
    /// what a person means by it.
    pub last_cat_walk_day: u64,
}

impl Default for PersistedState {
    fn default() -> Self {
        Self {
            character: DEFAULT_CHARACTER.to_string(),
            position: None,
            sound_muted: false,
            injection_enabled: true,
            injection_confirmed: false,
            keytap_enabled: false,
            onboarded: false,
            prompt_count: 0,
            last_cat_walk_day: 0,
        }
    }
}

impl PersistedState {
    /// Reads state from disk, falling back to defaults for a missing or
    /// unreadable file. A corrupt state file must never stop the pet booting.
    pub fn load() -> Self {
        let Some(path) = state_path() else {
            eprintln!("[pixelpal] $HOME unset; running with default state");
            return Self::default();
        };
        match fs::read_to_string(&path) {
            Ok(raw) => serde_json::from_str(&raw).unwrap_or_else(|err| {
                eprintln!("[pixelpal] state.json unreadable ({err}); using defaults");
                Self::default()
            }),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Self::default(),
            Err(err) => {
                eprintln!("[pixelpal] could not read state.json ({err}); using defaults");
                Self::default()
            }
        }
    }

    /// Writes state via a temp file + rename so a crash mid-write cannot leave
    /// a truncated state.json behind.
    pub fn save(&self) -> io::Result<()> {
        let path = state_path()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "$HOME is not set"))?;
        let dir = path.parent().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "state path has no parent")
        })?;
        fs::create_dir_all(dir)?;
        let body = serde_json::to_string_pretty(self)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, body)?;
        fs::rename(&tmp, &path)
    }
}

fn state_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(
        PathBuf::from(home)
            .join(APP_SUPPORT_SUBDIR)
            .join(STATE_FILE),
    )
}

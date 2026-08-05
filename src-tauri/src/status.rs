//! What the companion reports back when Claude asks how it is doing.
//!
//! This is the half of the MCP surface that flows *upwards*: `get_companion_status`
//! is how Claude finds out it has been poked, or whipped (HANDOFF §3b). The
//! counters are deltas — "since you last asked" — so reading them clears them.

use std::sync::Mutex;

use serde::Serialize;

const DEFAULT_EFFORT: &str = "high";
const DEFAULT_MOOD: &str = "idle";

#[derive(Debug, Clone, Serialize)]
pub struct CompanionStatus {
    /// Current animation mode: idle, think, work, scared, …
    pub mood: String,
    /// Armed weapon key, if the user is currently threatening the companion.
    pub armed: Option<String>,
    pub character: String,
    pub effort: String,
    /// Pokes since the last `get_companion_status` call.
    pub pokes: u32,
    /// Strikes since the last `get_companion_status` call.
    pub strikes: u32,
}

pub struct Status(Mutex<CompanionStatus>);

impl Default for Status {
    fn default() -> Self {
        Self(Mutex::new(CompanionStatus {
            mood: DEFAULT_MOOD.to_string(),
            armed: None,
            character: String::new(),
            effort: DEFAULT_EFFORT.to_string(),
            pokes: 0,
            strikes: 0,
        }))
    }
}

impl Status {
    /// The overlay pushes this whenever the mode or armed weapon changes.
    pub fn set_mood(&self, mood: String, armed: Option<String>) {
        if let Ok(mut guard) = self.0.lock() {
            guard.mood = mood;
            guard.armed = armed;
        }
    }

    pub fn set_character(&self, character: String) {
        if let Ok(mut guard) = self.0.lock() {
            guard.character = character;
        }
    }

    pub fn set_effort(&self, effort: String) {
        if let Ok(mut guard) = self.0.lock() {
            guard.effort = effort;
        }
    }

    pub fn note_poke(&self) {
        if let Ok(mut guard) = self.0.lock() {
            guard.pokes = guard.pokes.saturating_add(1);
        }
    }

    pub fn note_strike(&self) {
        if let Ok(mut guard) = self.0.lock() {
            guard.strikes = guard.strikes.saturating_add(1);
        }
    }

    /// Reads the status without touching the counters — for anything that is
    /// merely *looking* (the info console), as opposed to Claude consuming the
    /// deltas via `get_companion_status`.
    pub fn peek(&self) -> CompanionStatus {
        self.0
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_else(|_| Self::default().peek())
    }

    /// Snapshots the status and resets the "since you last asked" counters.
    pub fn take(&self) -> CompanionStatus {
        let Ok(mut guard) = self.0.lock() else {
            return CompanionStatus {
                mood: DEFAULT_MOOD.to_string(),
                armed: None,
                character: String::new(),
                effort: DEFAULT_EFFORT.to_string(),
                pokes: 0,
                strikes: 0,
            };
        };
        let snapshot = guard.clone();
        guard.pokes = 0;
        guard.strikes = 0;
        snapshot
    }
}

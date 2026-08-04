//! `pixelpal-mcp` — the MCP server, so Claude can talk to its body.
//!
//! Hooks are push (Claude's activity moves the pet); MCP is pull/act (Claude
//! deliberately addressing the pet). Both directions are needed for it to feel
//! alive — HANDOFF §3b.
//!
//! JSON-RPC 2.0 over stdio, hand-rolled. The three methods MCP actually needs
//! here are `initialize`, `tools/list` and `tools/call`; a framework would bring
//! an async runtime along for that.
//!
//! stdout carries protocol only. Anything diagnostic goes to stderr, because a
//! stray println here corrupts the stream and takes the session's tooling down
//! with it.

mod bridge;

use std::io::{BufRead, Write};

use serde_json::{json, Value};

/// Latest MCP revision this server is written against.
const PROTOCOL_VERSION: &str = "2025-06-18";
/// Revisions we will happily speak if the client asks for them.
const SUPPORTED_PROTOCOLS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

const SERVER_NAME: &str = "pixelpal";
const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

const MOODS: [&str; 7] = ["idle", "think", "work", "sleep", "irr", "scared", "celebrate"];
const CHARACTERS: [&str; 6] = ["suit", "thot", "nerd", "cat", "dog", "desi"];
const EFFORTS: [&str; 4] = ["low", "medium", "high", "MAXIMUM"];

fn main() {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();

    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        let Some(response) = handle_line(line) else { continue };
        if writeln!(stdout, "{response}").is_err() || stdout.flush().is_err() {
            break; // client went away
        }
    }
}

/// Returns the response to write, or None for notifications.
fn handle_line(line: &str) -> Option<String> {
    let request: Value = match serde_json::from_str(line) {
        Ok(value) => value,
        Err(err) => return Some(error_response(Value::Null, -32700, &format!("parse error: {err}"))),
    };

    let id = request.get("id").cloned();
    let method = request["method"].as_str().unwrap_or_default();

    // Notifications (no id) are acknowledged by staying silent.
    let id = id?;

    let result = match method {
        "initialize" => Ok(initialize(&request["params"])),
        "tools/list" => Ok(json!({ "tools": tool_definitions() })),
        "tools/call" => Ok(call_tool(&request["params"])),
        "ping" => Ok(json!({})),
        _ => Err((-32601, format!("unknown method: {method}"))),
    };

    Some(match result {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string(),
        Err((code, message)) => error_response(id, code, &message),
    })
}

fn error_response(id: Value, code: i64, message: &str) -> String {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message }
    })
    .to_string()
}

fn initialize(params: &Value) -> Value {
    // Echo the client's revision when we know it, so we never force a downgrade.
    let requested = params["protocolVersion"].as_str().unwrap_or(PROTOCOL_VERSION);
    let version = if SUPPORTED_PROTOCOLS.contains(&requested) { requested } else { PROTOCOL_VERSION };

    json!({
        "protocolVersion": version,
        "capabilities": { "tools": {} },
        "serverInfo": { "name": SERVER_NAME, "version": SERVER_VERSION },
        "instructions": "PixelPal is a pixel companion living on the user's desktop. \
Use say() to speak through it, set_mood() to reflect what you are doing, notify() when you need \
the user, and celebrate() when work lands. Call get_companion_status() to find out whether the \
user has been poking — or hitting — the companion."
    })
}

fn enum_schema(name: &str, values: &[&str], description: &str) -> Value {
    json!({ name: { "type": "string", "enum": values, "description": description } })
}

fn tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "name": "say",
            "description": "Speak through the companion: shows a speech bubble above its head.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "text": { "type": "string", "description": "What the companion says. Keep it short — it is a small bubble." },
                    "seconds": { "type": "number", "description": "How long the bubble stays up. Defaults to 2.2s." }
                },
                "required": ["text"]
            }
        }),
        json!({
            "name": "set_mood",
            "description": "Set what the companion is doing, to mirror your current activity.",
            "inputSchema": {
                "type": "object",
                "properties": enum_schema("mood", &MOODS, "The companion's mood."),
                "required": ["mood"]
            }
        }),
        json!({
            "name": "notify",
            "description": "Get the user's attention: speech bubble, a native macOS notification, and the companion waves.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "title": { "type": "string" },
                    "body": { "type": "string" },
                    "sound": { "type": "boolean", "description": "Play the alert sound. Defaults to true." }
                },
                "required": ["title", "body"]
            }
        }),
        json!({
            "name": "celebrate",
            "description": "The companion does a victory dance. Use it when a task actually lands.",
            "inputSchema": { "type": "object", "properties": {} }
        }),
        json!({
            "name": "switch_character",
            "description": "Swap the companion for a different character. It parachutes back in.",
            "inputSchema": {
                "type": "object",
                "properties": enum_schema("who", &CHARACTERS, "Which character to become."),
                "required": ["who"]
            }
        }),
        json!({
            "name": "get_companion_status",
            "description": "Ask the companion how it is doing: current mood, armed weapon, and how many times the user has poked or hit it since you last asked. This is how you find out you were whipped.",
            "inputSchema": { "type": "object", "properties": {} }
        }),
        json!({
            "name": "set_effort",
            "description": "Record the effort level the user has dialled in (via THE NERF, or a missed gun shot).",
            "inputSchema": {
                "type": "object",
                "properties": enum_schema("level", &EFFORTS, "Effort level."),
                "required": ["level"]
            }
        }),
        json!({
            "name": "kill_session",
            "description": "DESTRUCTIVE. Terminates the Claude Code session you are running in — used when the user shoots the companion and hits. Requires confirm: true.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "confirm": { "type": "boolean", "description": "Must be true. Without it, nothing happens." }
                },
                "required": ["confirm"]
            }
        }),
    ]
}

fn call_tool(params: &Value) -> Value {
    let name = params["name"].as_str().unwrap_or_default();
    let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));

    match dispatch(name, &args) {
        Ok(text) => json!({ "content": [{ "type": "text", "text": text }] }),
        Err(message) => json!({
            "content": [{ "type": "text", "text": message }],
            "isError": true
        }),
    }
}

/// Rejects anything not in `allowed`, so a typo becomes a clear error rather
/// than a companion silently doing nothing.
fn one_of(args: &Value, key: &str, allowed: &[&str]) -> Result<String, String> {
    let value = args[key]
        .as_str()
        .ok_or_else(|| format!("`{key}` is required"))?;
    if !allowed.contains(&value) {
        return Err(format!("`{key}` must be one of: {}", allowed.join(", ")));
    }
    Ok(value.to_string())
}

fn dispatch(name: &str, args: &Value) -> Result<String, String> {
    match name {
        "say" => {
            let text = args["text"].as_str().ok_or("`text` is required")?;
            bridge::send("say", args)?;
            Ok(format!("said: {text}"))
        }
        "set_mood" => {
            let mood = one_of(args, "mood", &MOODS)?;
            bridge::send("set_mood", args)?;
            Ok(format!("mood is now {mood}"))
        }
        "notify" => {
            args["title"].as_str().ok_or("`title` is required")?;
            args["body"].as_str().ok_or("`body` is required")?;
            bridge::send("notify", args)?;
            Ok("notified the user".to_string())
        }
        "celebrate" => {
            bridge::send("celebrate", args)?;
            Ok("the companion is dancing".to_string())
        }
        "switch_character" => {
            let who = one_of(args, "who", &CHARACTERS)?;
            bridge::send("switch_character", args)?;
            Ok(format!("the companion is now {who}"))
        }
        "set_effort" => {
            let level = one_of(args, "level", &EFFORTS)?;
            bridge::send("set_effort", args)?;
            Ok(format!("effort level is now {level}"))
        }
        "get_companion_status" => {
            let status = bridge::query("status")?;
            serde_json::to_string_pretty(&status)
                .map_err(|err| format!("could not read the status: {err}"))
        }
        "kill_session" => kill_session(args),
        _ => Err(format!("unknown tool: {name}")),
    }
}

/// Terminates the Claude Code session this server is running inside.
///
/// A stdio MCP server is spawned *by* the session, so our parent process is the
/// `claude` process — no PID hunting, no guessing which session to kill when
/// several are open. That is the whole reason this lives in the MCP binary
/// rather than in the app.
///
/// Destructive by definition, so it is inert without `confirm: true`.
fn kill_session(args: &Value) -> Result<String, String> {
    if args["confirm"].as_bool() != Some(true) {
        return Err("kill_session did nothing: it requires confirm: true.".to_string());
    }

    let parent = std::os::unix::process::parent_id();
    if parent <= 1 {
        return Err("could not identify the Claude Code session to end.".to_string());
    }

    // `kill` rather than a libc dependency: one process, one signal, no crate.
    let status = std::process::Command::new("/bin/kill")
        .arg("-TERM")
        .arg(parent.to_string())
        .status()
        .map_err(|err| format!("could not end the session: {err}"))?;

    if status.success() {
        Ok(format!("session {parent} terminated. it was nice knowing you."))
    } else {
        Err("could not end the session.".to_string())
    }
}

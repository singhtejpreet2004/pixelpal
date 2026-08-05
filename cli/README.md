# `cli/` — the two binaries that connect PixelPal to Claude Code

| Crate | Binary | Role |
|---|---|---|
| [`pixelpal-emit/`](pixelpal-emit) | `pixelpal-emit` | Hook shim. Claude Code activity → one JSON line on the bus. **Push.** |
| [`pixelpal-mcp/`](pixelpal-mcp) | `pixelpal-mcp` | Stdio MCP server. Claude deliberately addressing the pet. **Pull / act.** |

Both are workspace members of the repo root `Cargo.toml`, alongside `src-tauri`.
Both talk to the same place: a unix socket at `/tmp/pixelpal.sock`, served by
[`src-tauri/src/bus.rs`](../src-tauri/src/bus.rs), which forwards everything into
the overlay's mode machine. Read [`docs/ARCHITECTURE.md`](../docs/ARCHITECTURE.md)
§M3 and §M4 for the reasoning behind everything below.

These binaries write to the user's `~/.claude/settings.json` (via the app) and one
of them can end the user's session. Treat changes here as security-relevant.

---

## Why these are separate binaries at all

This is the interesting design decision in the repo.

**A Claude Code hook runs on every single tool call.** Whatever the hook command
is, its cost is paid by the user, in their terminal, in the middle of their work.
So `pixelpal-emit` is deliberately the smallest possible program: it writes one
JSON line to a unix socket and exits. No Tauri, no async runtime, no MCP
framework — just `std` plus `serde_json` (see
[`pixelpal-emit/Cargo.toml`](pixelpal-emit/Cargo.toml), one dependency).

ARCHITECTURE.md §M3 records the measurement: **~2.75 ms per invocation against a
2.1 ms bare `/usr/bin/true` baseline on an M4 Pro** — roughly 0.65 ms of actual
work, inside the brief's 5 ms budget. (Cited as measured there; this README does
not re-measure it. Reproduce with `hyperfine` if you change the shim.)

On top of that, hooks are installed with `"async": true`
([`hooks.rs:182`](../src-tauri/src/hooks.rs)), so Claude Code fires them without
waiting at all. The shim's cost is already negligible; `async` makes it zero.

**The second rule is that it must never break a Claude session.** Every failure
path in `pixelpal-emit` exits 0 in silence:

- No arguments → return.
- Socket file missing, or stale after a crash → `UnixStream::connect` fails →
  return. (Verified by hand: with the app not running, `pixelpal-emit prompt`
  exits 0 against a leftover socket.)
- Write fails, times out, or the JSON cannot be serialised → ignored.
- stdin unreadable or not JSON → the error-upgrade is skipped, the base event is
  still sent.

There is no error output, no non-zero exit, no retry. A desktop pet is never
worth failing somebody's hook over.

The MCP server is a separate binary because it has the opposite shape: it is
long-lived, spawned by the `claude` process, speaks JSON-RPC on stdio, and needs
to read answers back. Fusing the two would drag the MCP protocol code into the
per-tool-call hot path for no reason — and, critically, `kill_session` only works
*because* the MCP server's parent process is the session (see below).

Neither binary is the app. The Tauri app can run with no Claude Code integration
at all; the bus just sits idle.

---

## `pixelpal-emit` — the hook shim

### Usage

```
pixelpal-emit <event> [--tool <name>] [--message <text>]
```

`<event>` is passed through verbatim; the shim does not validate it. The overlay
([`ui/machine.js`](../ui/machine.js) `applyHookEvent`) recognises:

| Event | Companion does |
|---|---|
| `session_start` | resets, disarms, plays `land` — "incoming…" |
| `prompt` | busy → `think` |
| `tool_start` | busy → `work` |
| `tool_end` | busy → `think` |
| `done` | `celebrate` |
| `attention` | attention / wave |
| `error` | `panic` (`freak`) |

Anything else is a silent no-op at the overlay, by design — the bus is
append-only and tolerant.

`--tool` and `--message` are accepted and forwarded as optional JSON fields.
Note that the hook entries `hooks.rs` installs pass **only the event name**, so in
the shipped configuration `tool` and `message` are never populated by hooks; they
exist for manual use and future callers.

### The line it writes

One JSON object, one `\n`, then the process exits:

```json
{"event":"tool_start"}
{"event":"error","tool":"Bash","message":"exit 1"}
```

Socket path: `/tmp/pixelpal.sock`, a constant duplicated in
[`pixelpal-emit/src/main.rs`](pixelpal-emit/src/main.rs),
[`pixelpal-mcp/src/bridge.rs`](pixelpal-mcp/src/bridge.rs) and
[`bus.rs`](../src-tauri/src/bus.rs) — the comments in all three say to keep them
in sync. The socket is created by the app at `chmod 0600`, because `/tmp` is
world-writable and otherwise any local user could drive your companion.

Timeouts are 50 ms for both read and write. `UnixStream` has no connect timeout,
but a local connect either succeeds instantly or fails instantly.

### stdin sniffing: deriving `error` from a tool result

HANDOFF §3a wants the pet to freak out on "error result detected", but Claude
Code (as of writing) has no dedicated error hook that is guaranteed present. So:

- On `tool_end` **only**, the shim reads the PostToolUse JSON payload from stdin.
- It upgrades the event to `error` if `tool_response.is_error == true` **or**
  `tool_response.success == false`.
- Only those explicit failure flags count. Inferring failure from stderr would
  have the pet panicking over harmless warnings.
- stdin is skipped entirely when it is a terminal (`IsTerminal`) — otherwise
  running the shim by hand would block until Ctrl-D.
- The read is capped at 256 KiB so a pathological tool result cannot make the
  shim expensive.

`hooks.rs` also installs `PostToolUseFailure` and `StopFailure` hooks that emit
`error` directly; the stdin sniffing is the fallback for Claude Code builds that
do not emit those events.

### When the app is not running

Nothing happens, quietly. Connect fails, `emit()` returns, exit code 0. Claude
Code is unaffected. Events fired while PixelPal is down are lost — there is no
queue or replay, and that is intentional: they describe a moment that has passed.

### How `hooks.rs` installs it

[`src-tauri/src/hooks.rs`](../src-tauri/src/hooks.rs) owns the whole install, and
it is deliberately conservative because `~/.claude/settings.json` is *the user's
file*:

- **Confirmed first, always.** Tray → "Install hooks…" shows a dialog naming what
  it will do and that a backup is taken; "Remove hooks" is confirmed too
  ([`tray.rs:370`](../src-tauri/src/tray.rs)). Nothing is written without a click.
- **Timestamped backup** to a sibling `settings.json.pixelpal-backup-<epoch>`
  before every install and uninstall.
- **Merge, never replace.** Unrelated keys and the user's own hooks survive.
- **Idempotent.** PixelPal entries are identified by the `pixelpal-emit` marker
  in the command string and pruned before re-inserting, so installing three times
  leaves exactly one copy.
- **Refuses rather than clobbers** a `settings.json` that is not valid JSON, is
  not an object, or has a non-object `hooks` key.
- **Reversible.** `uninstall` removes exactly what `install` added, and drops the
  `hooks` key entirely if nothing else is left.
- Writes via a temp file + `rename`, so a crash mid-write cannot truncate the
  file.

The merge logic (`apply_hooks` / `strip_hooks`) is a pure function precisely so
these guarantees are unit-tested — see the `mod tests` at the bottom of
`hooks.rs`; run them with `cargo test --manifest-path src-tauri/Cargo.toml`.

The hook → event map it installs (`HOOK_SPECS`):

| Claude Code hook | Matcher | Emits |
|---|---|---|
| `SessionStart` | — | `session_start` |
| `UserPromptSubmit` | — | `prompt` |
| `PreToolUse` | `Bash\|Edit\|Write` | `tool_start` |
| `PostToolUse` | — | `tool_end` |
| `Stop` | — | `done` |
| `Notification` | — | `attention` |
| `PostToolUseFailure` | — | `error` |
| `StopFailure` | — | `error` |

`PreToolUse` matches only the tools that mean visible work; matching everything
would put the pet at its laptop for trivia like `Read` and `work` would stop
meaning anything.

Each entry looks like:

```json
{
  "matcher": "Bash|Edit|Write",
  "hooks": [
    { "type": "command", "command": "\"/Users/you/.pixelpal/bin/pixelpal-emit\" tool_start", "async": true }
  ]
}
```

### One hook, end to end

```mermaid
sequenceDiagram
    participant CC as Claude Code
    participant EM as pixelpal-emit
    participant BUS as bus.rs
    participant APP as Tauri core
    participant OV as overlay

    CC->>EM: run hook command, JSON payload on stdin
    EM->>EM: tool_end + is_error → upgrade to error
    EM->>BUS: one JSON line on /tmp/pixelpal.sock
    EM-->>CC: exit 0, ~2.75 ms, never fails the session
    BUS->>APP: emit pixelpal://hook
    APP->>OV: applyHookEvent
    OV-->>OV: setMode, next 150 ms tick paints it
```

---

## `pixelpal-mcp` — the MCP server

### Hand-rolled JSON-RPC over stdio

No MCP framework. The surface actually needed is `initialize`, `tools/list`,
`tools/call` and `ping` — four methods — and every Rust MCP framework brings an
async runtime with it, which for four methods would multiply the binary size for
nothing (see the comment in [`Cargo.toml`](pixelpal-mcp/Cargo.toml) and
ARCHITECTURE.md §M4). Dependencies: `serde_json`, and that is all.

- Reads line-delimited JSON-RPC 2.0 from stdin, writes responses to stdout.
- Notifications (no `id`) are acknowledged by staying silent.
- `initialize` echoes the client's protocol revision when it is one of
  `2025-06-18`, `2025-03-26`, `2024-11-05`, so a client is never forced to
  downgrade. Otherwise it reports `2025-06-18`.
- **stdout carries protocol only.** Every diagnostic goes to stderr. One stray
  `println!` corrupts the stream and takes the session's whole tool layer down
  with it. If you edit this crate, remember that.
- Unknown method → JSON-RPC `-32601`. Unparseable line → `-32700`.
- Tool-level failures come back as a normal result with `"isError": true`, which
  is what MCP expects — not a JSON-RPC error.

### Tools

| Tool | Parameters | Effect |
|---|---|---|
| `say` | `text` (string, required), `seconds` (number, default 2.2 s) | Speech bubble above the pet's head. |
| `set_mood` | `mood` ∈ `idle`, `think`, `work`, `sleep`, `irr`, `scared`, `celebrate` | Mirrors what Claude is doing. |
| `notify` | `title`, `body` (strings, required), `sound` (bool, default true) | Bubble + native macOS notification + wave. |
| `celebrate` | none | Victory dance. |
| `switch_character` | `who` ∈ `suit`, `thot`, `nerd`, `cat`, `dog`, `desi` | Swaps character; it parachutes back in. |
| `set_effort` | `level` ∈ `low`, `medium`, `high`, `MAXIMUM` | Records the effort dial's position. |
| `get_companion_status` | none | Reads mood, armed weapon, character, effort, and poke/strike **deltas**. |
| `kill_session` | `confirm` (bool, must be `true`) | **Destructive.** Ends the Claude Code session. See below. |

Enum arguments are validated in-process (`one_of`), so a typo returns a clear
error instead of the companion silently doing nothing.

Two honest scope notes, straight from the source:

- `set_effort` **records** the level and reports it back through
  `get_companion_status`. There is no supported API for re-configuring a live
  session's model or effort, so the real behaviour is "the pet knows where the
  dial is pointing, and Claude can read it."
- `get_companion_status` counters are deltas — reading them clears them
  ([`status.rs`](../src-tauri/src/status.rs) `take()`). The in-app info console
  uses `peek()` instead, so merely looking at the numbers does not eat Claude's.

### Bridging to the overlay

[`bridge.rs`](pixelpal-mcp/src/bridge.rs) opens the same `/tmp/pixelpal.sock`,
with a 500 ms read/write timeout so a wedged app cannot hang a tool call. Two
shapes go over the wire:

```json
{"event":"mcp","tool":"say","args":{"text":"hello"}}
{"query":"status"}
```

`bus.rs` routes them: a `query` is answered with one JSON line on the same
connection; an `mcp` event is either applied Rust-side (`switch_character` goes
through the same path as the tray so the menu-bar face, the checkmark and
`state.json` all move together; `set_effort` updates `Status`) or forwarded to
the overlay as `pixelpal://mcp`.

If the app is not running, every tool returns
`PixelPal is not running — start the app and try again.` with `isError: true`.

### Worked example

Verified by hand against the built binary:

```console
$ printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"say","arguments":{"text":"hi"}}}' \
  | ./target/release/pixelpal-mcp
{"id":1,"jsonrpc":"2.0","result":{"capabilities":{"tools":{}},"instructions":"PixelPal is a pixel companion…","protocolVersion":"2025-06-18","serverInfo":{"name":"pixelpal","version":"0.2.0"}}}
{"id":2,"jsonrpc":"2.0","result":{"content":[{"text":"PixelPal is not running — start the app and try again.","type":"text"}],"isError":true}}
```

With the app running, that second line comes back as
`{"content":[{"type":"text","text":"said: hi"}]}` and the bubble appears.

### `kill_session` — read this one carefully

Location: [`pixelpal-mcp/src/main.rs`](pixelpal-mcp/src/main.rs), `fn kill_session`.
It is the only code in either binary that does something irreversible.

**Why it lives in the MCP binary specifically.** A stdio MCP server is spawned
*by* the Claude Code session, so `std::os::unix::process::parent_id()` **is** the
`claude` process. No PID hunting, no `pgrep claude`, no chance of killing the
wrong session when several terminals are open. That property does not exist
anywhere else in the codebase, which is exactly why the tool is here and not in
the app.

**What it actually does**, verbatim from the source:

1. Returns an error string and does nothing unless `args["confirm"] == true`.
2. Refuses if `parent_id() <= 1` (orphaned / no identifiable parent).
3. Runs `/bin/kill -TERM <parent_pid>` — `SIGTERM`, not `SIGKILL`, and shelling
   out rather than taking a `libc` dependency for one signal.

**Safeguards, precisely.** The only guard enforced inside this binary is
`confirm: true` plus the parent-PID sanity check. There is no settings toggle, no
first-use dialog and no user-facing prompt in `pixelpal-mcp` — the tool
description tells the model it is destructive and requires `confirm`, and the
model is trusted to honour that. Reviewers should read the `confirm` flag as a
guard against accidental invocation, **not** as user consent.

The user-facing confirmation for the gun lives on the *other* path, in the
overlay: [`ui/main.js`](../ui/main.js) `applyStrike` calls `confirmKill()` before
every kill, every time — not just the first — and skips the whole thing during
the tutorial ("sparring") mode.

**Inconsistency worth knowing about:** the tool's own description says it is
"used when the user shoots the companion and hits", but in the shipped overlay a
gun hit invokes the Tauri command `strike_kill_session`
([`lib.rs:176`](../src-tauri/src/lib.rs)), which goes to
[`injector.rs`](../src-tauri/src/injector.rs) `kill_claude_session()` — a
*different* mechanism that sends Ctrl-C twice to a tmux pane and declines
outright when tmux is not in use. So there are two kill paths:

| Path | Trigger | Mechanism | Consent |
|---|---|---|---|
| `injector::kill_claude_session` | THE GUN, a hit, in-app | Ctrl-C ×2 to the tmux pane; refuses without tmux | Dialog, every time |
| MCP `kill_session` | Claude calling the tool | `SIGTERM` to the MCP server's parent | `confirm: true` only |

ARCHITECTURE.md frames this as intentional (the tmux path declines rather than
guessing; the MCP tool "covers that case properly"), but nothing in the shipped
overlay currently routes a gun hit through the MCP tool. Flagging it as an
inconsistency between the tool description and the wiring, not as a bug fix.

### Claude → tool → overlay, and the read-back

```mermaid
sequenceDiagram
    participant CL as Claude
    participant MC as pixelpal-mcp
    participant BUS as bus.rs
    participant ST as Status (Rust)
    participant OV as overlay

    CL->>MC: tools/call say
    MC->>BUS: {"event":"mcp","tool":"say",...}
    alt switch_character or set_effort
        BUS->>ST: apply, move tray + state.json too
    else other tools
        BUS->>OV: forward as pixelpal://mcp
        OV-->>OV: animate
    end
    MC-->>CL: tool result

    Note over OV,ST: overlay pushes mood + armed weapon<br/>to Rust on every change

    CL->>MC: tools/call get_companion_status
    MC->>BUS: {"query":"status"}
    BUS->>ST: take() — reading clears the deltas
    ST-->>BUS: mood, armed, effort, pokes, strikes
    BUS-->>MC: one JSON line, same connection
    MC-->>CL: tool result
```

---

## Building and installing

Both crates are workspace members, so a workspace build produces them next to the
app binary. From the repo root:

```bash
# just these two
cargo build --release -p pixelpal-emit -p pixelpal-mcp

# everything, which is what the app expects to find
cargo build --release
```

Output lands in `target/release/pixelpal-emit` and `target/release/pixelpal-mcp`
(~320 KB and ~371 KB respectively at the time of writing). The workspace root
`Cargo.toml` sets the release profile for both: `lto`, `codegen-units = 1`,
`opt-level = "s"`, `panic = "abort"`, `strip = true` — size matters for a ~10 MB
menu-bar app, speed matters because the shim runs on every hook.

Lint and test:

```bash
cargo clippy --all-targets
cargo test --manifest-path src-tauri/Cargo.toml   # the hooks.rs merge tests
```

### Installing

The supported route is the tray menu: **Install hooks…** and **Install MCP
server**, both behind confirmation dialogs.

Under the hood, both `hooks.rs` and `mcp.rs` **copy the built binary to
`~/.pixelpal/bin/`** and register *that* absolute path. This matters: Claude
Code's `settings.json` and MCP config store a literal path, and a path into
`target/release/` would break on `cargo clean`, on a rebuild that moves the
binary, or as soon as the `.app` bundle is moved. `~/.pixelpal/bin/` is stable
for the life of the install. Both copies `remove_file` before `fs::copy`, because
writing over a binary that is currently executing fails with `ETXTBSY` — and the
emit shim or an MCP server may well be running at that moment.

`hooks.rs` finds the source binary next to the running app (the workspace target
dir under `tauri dev`, the bundle's `MacOS/` directory when packaged), falling
back to the already-installed copy so a repair-install works after a `cargo
clean`.

MCP registration shells out to the CLI rather than editing Claude Code's config:

```bash
claude mcp add pixelpal --scope user ~/.pixelpal/bin/pixelpal-mcp
```

`mcp.rs` runs `claude mcp remove pixelpal --scope user` first and ignores the
result, because `mcp add` errors when the name is taken and re-registering is the
normal case. It also locates the `claude` binary by checking known install paths
(`~/.local/bin`, `~/.claude/local`, `~/.bun/bin`, `/opt/homebrew/bin`,
`/usr/local/bin`) — a GUI app launched from Finder does not inherit a shell PATH.

Restart your Claude Code session after registering; MCP servers are picked up at
session start.

---

> **After changing `pixelpal-emit`, reinstall the hooks.** The hook command in
> `~/.claude/settings.json` is an absolute path to a *copy* at
> `~/.pixelpal/bin/pixelpal-emit`, installed once. Rebuilding the workspace does
> not touch that copy, so Claude Code keeps running the old shim and your change
> appears to do nothing. Use the tray: **Claude Code → Reinstall hooks**. The
> info console shows `HOOKS: STALE — REINSTALL` when the two differ.

## Debugging

**Watch the live event stream.** With PixelPal running, the socket is the whole
debugging story:

```bash
nc -U /tmp/pixelpal.sock
```

**Inject an event by hand** — this is how you exercise the overlay without
Claude Code:

```bash
echo '{"event":"prompt"}'                 | nc -U /tmp/pixelpal.sock
echo '{"event":"error","message":"boom"}' | nc -U /tmp/pixelpal.sock
echo '{"query":"status"}'                 | nc -U /tmp/pixelpal.sock   # prints one JSON line back
```

**Test the shim directly:**

```bash
./target/release/pixelpal-emit tool_start                        # pet goes to work
./target/release/pixelpal-emit done --message "shipped it"       # celebration

# exercise the stdin error-upgrade (must be piped, not a terminal)
echo '{"tool_response":{"is_error":true}}' | ./target/release/pixelpal-emit tool_end
# → the pet panics, because tool_end was upgraded to error

# with the app stopped, confirm it stays silent and succeeds
./target/release/pixelpal-emit prompt; echo "exit=$?"   # exit=0, no output
```

**Test the MCP server directly** by piping JSON-RPC lines into it, as in the
worked example above. Because stdout is protocol-only, anything unexpected on
stdout is a bug — add `eprintln!` for diagnostics, never `println!`.

**The app's side:** `bus.rs` logs malformed lines, unknown queries, accept
failures and forwarding errors to stderr, prefixed `[pixelpal]`. Run `pnpm dev`
and watch the terminal.

A leftover `/tmp/pixelpal.sock` after a crash is harmless — the app clears the
path before binding, and connecting to a stale socket fails immediately, which is
the same silent no-op as the app not running.

---

## Reviewer checklist for changes here

- Does `pixelpal-emit` still exit 0 on every path? Any new `?`, `unwrap`, or
  non-zero exit is a regression.
- Did anything land on `pixelpal-mcp`'s stdout that is not a JSON-RPC response?
- Does `hooks.rs` still back up, merge, and stay idempotent? The unit tests cover
  this — extend them rather than trusting a manual check.
- Is a new destructive capability guarded by more than the model's good manners?
- Did the socket path change in one crate but not the other two?

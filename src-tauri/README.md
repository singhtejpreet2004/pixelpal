# `src-tauri/` — the Rust backend

Everything PixelPal does that a WebView cannot: window placement and
click-through, the unix-socket event bus, the menu-bar tray, macOS permissions,
persistence, and the two halves of the Claude Code integration.

The WebView owns *what the pet looks like* and *when it changes mode*. Rust owns
*everything the pet touches on your machine*. That split is deliberate — see
`docs/ARCHITECTURE.md` §"The machine owns *when*, the renderer owns *what*".

The crate is `pixelpal` (lib name `pixelpal_lib`); `src/main.rs` is a seven-line
shim that calls `pixelpal_lib::run()`. Two sibling binaries live outside this
directory, in the same Cargo workspace:

| Crate | Path | Role |
| --- | --- | --- |
| `pixelpal-emit` | `cli/pixelpal-emit/` | Hook shim. One JSON line to the socket, then exit. |
| `pixelpal-mcp` | `cli/pixelpal-mcp/` | Stdio MCP server. JSON-RPC in, socket messages out. |

---

## Module map

| File | Responsibility | Key decision |
| --- | --- | --- |
| `lib.rs` | Tauri builder, managed state, every `#[tauri::command]`, window placement | Commands are thin; the interesting logic lives in the module they delegate to. `place_window` / `clamp_onto_monitor` pull a restored position back onto a monitor that still exists, so unplugging a display cannot strand the pet off-screen. |
| `main.rs` | Binary entry point | Nothing but `pixelpal_lib::run()`. |
| `overlay.rs` | Click-through hit-testing for the overlay and onboarding windows | Polls the cursor at ~30 Hz from Rust, because a window with `set_ignore_cursor_events(true)` can never observe the cursor coming back (see below). |
| `state.rs` | `state.json` load/save | Path derived from `$HOME`, not Tauri's identifier-derived app-data dir, so the documented path is the real one. Writes via temp-file + rename. |
| `tray.rs` | Menu-bar icon and menu — the app's only chrome | Tray faces are `include_bytes!`-embedded PNGs, so switching character cannot fail on a runtime path lookup. Rust holds menu *labels* only; `ui/characters.js` remains the source of the companion's voice. |
| `bus.rs` | Unix-socket event bus: bind, read JSON lines, forward to the WebView | One append-only stream for hooks + MCP + tray, so ordering stays sane and the socket is `nc`-debuggable. Socket is chmod `0600` because `/tmp` is world-writable. |
| `hooks.rs` | Installs/removes PixelPal's hooks in `~/.claude/settings.json` | Hooks, not log-parsing: hooks are the supported extension surface. Back up first, merge never replace, idempotent, fully reversible — entries are identified by the `pixelpal-emit` marker in their command. |
| `mcp.rs` | Registers the MCP server with Claude Code | Shells out to `claude mcp add … --scope user` rather than editing Claude's config directly; the CLI owns that file's shape. Also holds `claude_binary()`, the PATH-independent CLI lookup a Finder-launched GUI app needs. |
| `injector.rs` | Types a weapon's prompt into the live session | The cascade, and the reasons it is shaped the way it is — [its own section below](#injectorrs--the-part-that-types-on-your-keyboard). |
| `keytap.rs` | System-wide key tap: keystroke hop + bare-**W** quick-draw | Listen-only `CGEventTap`, keycode only, off by default. macOS refusing to create the tap is the only way to learn the Input Monitoring state. |
| `notify.rs` | Native notifications + Focus awareness | macOS is the arbiter for the banner (no permission needed, Focus rules applied for us). Only *our own* alert sound is suppressed locally, best-effort — PixelPal never asks for Full Disk Access to read Focus state. |
| `console.rs` | The character / weapon / info consoles in their own window | A real focusable window, so the overlay never has to give up click-through to take keyboard input. `console_state` **peeks** at the status so opening the info panel does not eat Claude's poke/strike deltas. |
| `status.rs` | What `get_companion_status` reports | `pokes`/`strikes` are deltas since the last read: `take()` snapshots and resets, `peek()` does not. |
| `onboarding.rs` | "THE HIRING PROCESS" — the one-time full-screen flow | The parachute drop is the **real** overlay on the **real** desktop; the flow window is click-through so the sparring lesson trains the actual pet. A watchdog releases the cursor after 4 s of frontend silence and hides the window after 15 s, because this window covers the whole display. |

---

## The three windows

All three are declared in `tauri.conf.json` — Rust never creates a window at
runtime, it only shows, hides, moves and resizes the declared ones.

| Label | Page | Size | Transparent | Decorations | Always on top | Focusable | Visible at launch | Click-through |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `overlay` | `index.html` | 240×220 | yes | none | yes | `focus: false` | yes | yes (`overlay.rs`) |
| `console` | `console.html` | 340×420 | yes | none | yes | `focus: true` | no | no |
| `onboarding` | `onboarding.html` | 1280×800, resized to cover the pet's monitor | yes | none | yes | `focus: true` | no | yes (`overlay.rs`) |

All three also set `shadow: false`, `resizable: false`, `skipTaskbar: true` and
`dragDropEnabled: false`. `macOSPrivateApi: true` is required for a genuinely
transparent WebView. The app runs as `ActivationPolicy::Accessory` plus
`LSUIElement` in `Info.plist` — no dock icon, no app menu.

CSP (`tauri.conf.json`): `default-src 'self'; img-src 'self' data:; style-src
'self' 'unsafe-inline'`. Capabilities (`capabilities/default.json`) are
deliberately minimal — `core:default` plus `dialog:allow-confirm`. Every window
mutation goes through PixelPal's own commands rather than a plugin permission
handed to the frontend.

### How click-through works, and why it is polled

The overlay window is much bigger than the visible pet (headroom for speech
bubbles and hover buttons). If the whole window accepted clicks it would eat
clicks meant for real work. So the window ignores cursor events *everywhere
except* the sprite's opaque bounding box.

The non-obvious part: **once `set_ignore_cursor_events(true)` is set, the WebView
stops receiving mouse events entirely**, so it can never observe the cursor
returning and ask to be made interactive again. Something outside the WebView has
to watch the pointer. `overlay.rs` therefore runs a thread per click-through
window at `POLL_INTERVAL = 33 ms` (~30 Hz), comparing `app.cursor_position()`
against the hit-rects the frontend last reported. Every window call is marshalled
onto the main thread (`run_on_main_thread`) because AppKit window and cursor APIs
are main-thread-only, and the window is only touched when the answer *changes*
(an `AtomicBool` mirrors the last pushed value).

`Interaction` holds a **list** of rects, not one:

- the overlay reports a single rect (`set_hit_rect`, one box recomputed from
  canvas alpha on every 150 ms tick);
- the onboarding window reports several at once (`onboarding::set_hit_rects`),
  because a card in the middle of the screen and the step dots in a corner are
  genuinely disjoint — their union would swallow half the display, and the
  sparring lesson needs the real pet underneath to stay pokeable.

Each window owns its own `Interaction`. Tauri's managed state is keyed by type,
so the two cannot each `manage` one; `Interactions` holds both and
`Interactions::for_label()` dispatches by window label. An unknown label yields
`None`, so a stray call from some future window cannot silently drive the
overlay. Empty rects are treated as "click straight through" — that is also the
state before the first frame is painted.

`drag_lock` forces the window interactive for the duration of a drag: the pointer
can outrun the window, and a dropped gesture mid-drag is worse than a frame of
over-eager hit-testing.

```mermaid
flowchart TD
  TICK["every 33 ms"] --> DRAG{"drag lock set?"}
  DRAG -->|yes| INTERACT["window accepts clicks"]
  DRAG -->|no| RECTS{"any non-empty hit rect?"}
  RECTS -->|no| IGNORE["set_ignore_cursor_events(true)"]
  RECTS -->|yes| CURSOR{"cursor inside a rect?"}
  CURSOR -->|yes| INTERACT
  CURSOR -->|no| IGNORE
  INTERACT --> CHANGED{"changed since last tick?"}
  IGNORE --> CHANGED
  CHANGED -->|no| TICK
  CHANGED -->|yes| APPLY["main thread: apply to window"]
  APPLY --> TICK
```

---

## The event bus

One unix socket at **`/tmp/pixelpal.sock`**, append-only JSON lines, one line per
event. Hooks, the MCP server and the tray all funnel into it, so ordering stays
sane and there is exactly one path into the state machine.

Line shapes:

```json
{"event":"prompt"}
{"event":"tool_start","tool":"Bash"}
{"event":"mcp","tool":"say","args":{"text":"hello"}}
{"query":"status"}
```

Anything with an `event` other than `"mcp"` is forwarded to the overlay WebView
as `pixelpal://hook`. `{"event":"mcp",…}` becomes `pixelpal://mcp`, except for
the two tools that change persisted state — `switch_character` and `set_effort` —
which are applied Rust-side first so the tray face, the menu checkmark,
`state.json` and the status report never disagree. `{"query":"status"}` is the
only request/response shape: it gets one JSON line back on the same connection.

Operational details: the socket is chmod `0600` (because `/tmp` is
world-writable, and without it any local user could drive someone else's
companion); a stale socket from a crash is removed before `bind()`; reads carry a
5 s timeout; each connection is handled on its own thread; malformed lines are
logged and skipped rather than fatal; and failing to bind at all is logged but
never fatal — the pet still works as a desktop companion without Claude Code
wired up. `bus::cleanup()` removes the socket on `RunEvent::Exit`.

### Debugging a running PixelPal with `nc`

This is the single most useful thing in the backend. With the app running:

```sh
# drive the state machine by hand
echo '{"event":"prompt"}'                       | nc -U /tmp/pixelpal.sock
echo '{"event":"tool_start","tool":"Bash"}'      | nc -U /tmp/pixelpal.sock
echo '{"event":"done"}'                          | nc -U /tmp/pixelpal.sock
echo '{"event":"error"}'                         | nc -U /tmp/pixelpal.sock

# exercise an MCP tool without Claude in the loop
echo '{"event":"mcp","tool":"say","args":{"text":"hello"}}' | nc -U /tmp/pixelpal.sock
echo '{"event":"mcp","tool":"celebrate","args":{}}'         | nc -U /tmp/pixelpal.sock

# ask the companion how it is doing (prints one JSON line back)
echo '{"query":"status"}' | nc -U /tmp/pixelpal.sock
```

No hooks, no MCP registration, no Claude Code session required. If a line on the
bus produces the right animation, the frontend is fine and the bug is upstream;
if it does not, the bug is in the WebView.

---

## Two-directional Claude Code integration

Both halves are required — neither alone makes the pet feel alive.

### Push — hooks (`hooks.rs` + `cli/pixelpal-emit`)

`hooks::install()` copies the `pixelpal-emit` shim to `~/.pixelpal/bin/` (a
stable absolute path that survives rebuilds and `cargo clean`) and merges hook
entries into `~/.claude/settings.json`. Every entry is `{"type":"command",
"command":"\"…/pixelpal-emit\" <event>", "async": true}` — `async` so Claude Code
never waits on the companion.

The installed map (`HOOK_SPECS`, from HANDOFF §3a):

| Claude Code hook | Matcher | Emits |
| --- | --- | --- |
| `SessionStart` | — | `session_start` |
| `UserPromptSubmit` | — | `prompt` |
| `PreToolUse` | `Bash\|Edit\|Write` | `tool_start` |
| `PostToolUse` | — | `tool_end` |
| `Stop` | — | `done` |
| `Notification` | — | `attention` |
| `PostToolUseFailure` | — | `error` |
| `StopFailure` | — | `error` |

`PreToolUse` matches only tools that mean visible work; matching everything would
put the pet at its laptop for trivia like `Read`.

The shim's contract, in priority order: **never break a Claude session** (exit 0
in silence on any failure — missing socket, no app running, anything), **never
block** (50 ms write timeout, no async runtime), **stay tiny** (std +
`serde_json`). On `tool_end` it inspects the hook's stdin payload and upgrades the
event to `error` when `tool_response.is_error == true` or
`tool_response.success == false` — explicit failure flags only, so the pet does
not panic over warnings. Stdin is capped at 256 KiB and skipped entirely when
stdin is a terminal (so running the shim by hand does not hang).

Editing `~/.claude/settings.json` is editing a file the user owns, so `hooks.rs`
backs up to a timestamped sibling first, merges rather than replaces (unrelated
settings and the user's own hooks survive), refuses to write at all if the file is
unparseable, is idempotent (installing three times leaves one copy), and
`uninstall()` removes exactly what `install()` added. Those properties are what
the module's unit tests cover.

### Pull/act — MCP (`mcp.rs` + `cli/pixelpal-mcp`)

`mcp::install()` copies the server to `~/.pixelpal/bin/pixelpal-mcp` and runs
`claude mcp add pixelpal --scope user <path>` (removing any existing registration
first, since `mcp add` errors on a taken name).

`pixelpal-mcp` speaks hand-rolled JSON-RPC 2.0 over stdio — `initialize`,
`tools/list`, `tools/call`, `ping` — because pulling an async runtime in for four
methods would triple a binary that ships inside a ~10 MB app. Protocol version
`2025-06-18`, with `2025-03-26` and `2024-11-05` accepted. **stdout carries
protocol only**; diagnostics go to stderr, because a stray `println!` corrupts
the stream.

The eight tools, verbatim from `cli/pixelpal-mcp/src/main.rs`:

| Tool | Arguments | Notes |
| --- | --- | --- |
| `say` | `text` (required), `seconds` | Speech bubble above the pet. |
| `set_mood` | `mood` (required) | One of `idle, think, work, sleep, irr, scared, celebrate`. |
| `notify` | `title`, `body` (required), `sound` | Bubble + native banner + wave. |
| `celebrate` | — | Victory dance. |
| `switch_character` | `who` (required) | One of `suit, thot, nerd, cat, dog, desi`. Applied Rust-side. |
| `get_companion_status` | — | Mood, armed weapon, character, effort, and poke/strike counts **since the last call** (reading clears them). |
| `set_effort` | `level` (required) | One of `low, medium, high, MAXIMUM`. Applied Rust-side. |
| `kill_session` | `confirm` (required) | **Destructive.** Inert without `confirm: true`. |

Enum arguments are validated against those lists, so a typo is a clear error
rather than a companion that silently does nothing.

`kill_session` lives in the MCP binary rather than in the app on purpose: a stdio
MCP server is spawned *by* the session, so `parent_id()` **is** the `claude`
process. No PID hunting, no guessing which of several open sessions to end. It
sends `SIGTERM` to that parent via `/bin/kill`.

### End-to-end

```mermaid
flowchart LR
  CC["Claude Code session"] -->|"hook fires"| EMIT["pixelpal-emit shim"]
  CC -->|"tools/call"| MCPBIN["pixelpal-mcp"]
  TRAY["tray menu / consoles"] --> APP
  EMIT -->|"JSON line"| SOCK["/tmp/pixelpal.sock"]
  MCPBIN -->|"JSON line"| SOCK
  SOCK --> BUS["bus.rs reader thread"]
  BUS -->|"pixelpal://hook"| APP["overlay WebView"]
  BUS -->|"pixelpal://mcp"| APP
  BUS -->|"switch_character / set_effort"| RUST["tray.rs + status.rs + state.json"]
  RUST --> APP
  APP --> FRAME["companion.js draws the frame"]
  APP -->|"report_mood"| STATUS["status.rs"]
  STATUS -->|"answers the status query"| SOCK
```

---

## `injector.rs` — the part that types on your keyboard

This module synthesises input into the user's terminal. It is written to be
obvious rather than clever, because that is the honest cost of shipping a feature
like this in an open-source project. Read it before anything else in the crate.

There is no supported API for injecting a user prompt into Claude Code, so
HANDOFF §3c specifies a cascade, tried in order:

1. **tmux** — `tmux send-keys -t <pane> -l <text>` then `Enter` into the pane
   running `claude`. Deterministic, needs no macOS permission, always preferred.
   The pane is found by `pane_current_command` first, then by walking each pane's
   process tree (depth-bounded to 8), because `claude` is often a `node` process
   whose command name does not say so.
2. **Accessibility** — synthesise keystrokes into a **named** app via
   `osascript`. Covers everyone not using tmux; requires the Accessibility
   permission.
3. **Clipboard** — `pbcopy` the text and tell the user to paste it. This keeps
   the feature honest instead of failing silently.

The result is reported back to the UI as a `Delivery` (`Tmux` /
`Accessibility(app)` / `Clipboard`), so the user always knows what just happened
on their machine.

### The three hard-won details in step 2

**The target is captured when the weapon is ARMED, not when the strike lands.**
Striking the companion means *clicking* it, and clicking it can bring PixelPal
itself to the front. A bare `keystroke` goes wherever the front happens to be —
so the prompt landed in PixelPal, or in whatever window was forward, and never in
the session it was meant for. Worse, `osascript` exits 0 in that case, so the
failure reported itself as a success and the clipboard fallback never ran. Arming
usually happens from the keyboard while the user is still looking at their
terminal, which is why `capture_injection_target` runs then. A frontmost app that
*is* PixelPal is not recorded (that happens when arming from the tray or a
console); the previous target is kept instead.

**The target is addressed by BUNDLE IDENTIFIER, not by name.** System Events
reports an app's *process* name, which is frequently not a name AppleScript can
resolve. Warp's process is called `stable`, and `tell application "stable"` fails
outright with **error -1728**; `tell application id "dev.warp.Warp-Stable"`
works. A human-readable display name is carried alongside purely so the UI can
name the app it typed into.

**The script asserts the target actually came forward before sending a key.**
`build_keystroke_script` produces:

```applescript
tell application id "<bundle-id>" to activate
delay 0.15
tell application "System Events"
    set frontId to bundle identifier of first application process whose frontmost is true
    if frontId is not "<bundle-id>" then error "could not bring the target app forward"
    keystroke "<text>"
    key code 36
end tell
```

The guard is the whole point, and the unit tests assert that it appears *before*
the `keystroke` line. A failed activation errors out and falls through to the
clipboard rather than typing a demand into whatever was in front. Both the bundle
id and the text are run through `escape_applescript`, and there is a test that a
hostile bundle id cannot break out of the string literal.

What this module will never do: type anything the user did not trigger; type into
an app it cannot identify (no target means the Accessibility step is *skipped*,
not guessed at); type into PixelPal itself (`is_self`, case-insensitive against
`dev.pixelpal.app`); or run at all without the settings toggle enabled.

### The consent model

Three separate things, deliberately:

- **`injection_enabled`** (in `state.json`) — a *preference*. Default `true` (it
  is the whole joke), always switchable off. When false, `strike` returns
  "prompt injection is switched off" and types nothing.
- **`injection_confirmed`** (in `state.json`) — *informed consent*, asked exactly
  once. Until it is set, the first strike still lands visually but opens a
  warning dialog that spells out the whole cascade; only the typing waits. A
  refusal sets both flags to false.
- **THE GUN** — confirmed by the frontend **every single time**, because it is
  destructive. `strike_kill_session` is only reached after that confirmation, and
  it only supports the tmux path: without tmux it declines rather than guess at a
  `claude` process and possibly kill the wrong one. It sends `C-c` twice, 120 ms
  apart, so the CLI shuts down cleanly instead of being SIGKILLed out from under
  itself. (The MCP `kill_session` tool covers the non-tmux case properly, because
  there the session is the server's own parent.)

```mermaid
flowchart TD
  S["strike(prompt)"] --> E{"injection_enabled?"}
  E -->|no| OFF["return: switched off"]
  E -->|yes| C{"injection_confirmed?"}
  C -->|no| ASK["show consent dialog, type nothing"]
  C -->|yes| TMUX{"tmux pane running claude?"}
  TMUX -->|yes| SEND["send-keys -l + Enter"]
  SEND -->|ok| DTMUX["Delivery::Tmux"]
  SEND -->|fails| AX
  TMUX -->|no| AX{"armed-time target,<br/>and not PixelPal?"}
  AX -->|no| CLIP
  AX -->|yes| ACT["activate by bundle id"]
  ACT --> CHECK{"frontmost == target?"}
  CHECK -->|no| CLIP["pbcopy the text"]
  CHECK -->|yes| KEYS["keystroke + key code 36"]
  KEYS -->|ok| DAX["Delivery::Accessibility(app)"]
  KEYS -->|error| CLIP
  CLIP --> DCLIP["Delivery::Clipboard"]
```

---

## `keytap.rs` — privacy posture

The overlay is click-through and non-focusable, and those are the same property:
a window that never takes focus never receives keystrokes either. So a bare `W`
pressed in your terminal cannot reach the pet through the WebView at all. The
alternative — registering `W` as a global shortcut — would hijack the letter W in
every application. Hence a system-level tap, exactly as HANDOFF §3a specifies.

The deal it makes:

- **Listen-only.** `CGEventTapOptions::ListenOnly`, `CGEventTapLocation::Session`,
  subscribed to `KeyDown` only. The handler always returns `None` — events are
  observed, never modified, never swallowed. Typing behaves identically whether
  the tap is running or not.
- **Keycode only.** It reads `KEYBOARD_EVENT_KEYCODE` and the modifier flags.
  Never characters, never text. It emits `pixelpal://keystroke` (the pet hops)
  and, for a bare W, `pixelpal://quickdraw`. Nothing about what you wrote is
  read, stored, or sent anywhere — there is no network code in this crate.
- **Off by default.** `keytap_enabled` starts false. The tray toggle explains what
  the tap does *before* macOS is asked for anything, and the checkbox snaps back
  if the permission is refused. Stopping is immediate.
- **Restarted on launch only if it was on**, and a failure there is silent by
  design: the permission may have been revoked since last launch, and the tray
  checkbox will correctly show it as off.

**Discovering the permission state.** There is no query — macOS simply refuses to
create the tap when Input Monitoring has not been granted, and that refusal is the
only signal available. `CGEventTap::new` failing is turned into the error string
that points at System Settings › Privacy & Security › Input Monitoring. Because a
successful tap then runs forever on its own thread's `CFRunLoop`, `start()`
distinguishes the two outcomes with a 750 ms `recv_timeout`: an error arrives
immediately, a timeout means the run loop is up.

**Auto-repeat is filtered for quick-draw.** macOS delivers a fresh `KeyDown` for
every auto-repeat tick, so without the `KEYBOARD_EVENT_AUTOREPEAT == 0` check,
*holding* W walks straight through the weapon cycle (whip → bat → slipper → gun →
nerf). The tutorial says "hold W", which made this the easiest bug in the app to
hit. The keystroke *hop* deliberately does not filter repeats — a held key is a
perfectly good reason for the pet to keep bouncing.

`pixelpal://keytap` is emitted whenever the tap starts or stops, so the overlay
can stand down its own `keydown` handler (needed when the tap is off) and avoid
arming twice for one physical press.

---

## `state.json`

**`~/Library/Application Support/PixelPal/state.json`.** The path is fixed by the
build brief (HANDOFF §6), so it is derived from `$HOME` rather than from Tauri's
identifier-derived app-data directory — otherwise the folder would be named after
the bundle identifier and the documented path would be a lie.

| Field | Default | Meaning |
| --- | --- | --- |
| `character` | `"nerd"` | Which companion is on screen. |
| `position` | `null` | Overlay position in logical screen pixels; `null` means "never placed", so use the bottom-right corner. |
| `sound_muted` | `false` | Master mute, from the tray. |
| `injection_enabled` | `true` | Preference: may the whip type at all. |
| `injection_confirmed` | `false` | Informed consent for the first strike. |
| `keytap_enabled` | `false` | System-wide key tap. |
| `onboarded` | `false` | Set once the hiring process is completed or explicitly skipped. |

Written via **temp file + rename** (`state.json.tmp` → `state.json`), so a crash
mid-write cannot leave a truncated file behind. Read is fault-tolerant in the
other direction: a missing, unreadable or corrupt file logs and falls back to
defaults rather than stopping the pet from booting. The struct carries
`#[serde(default)]`, so a state file written by an older build — missing fields a
later milestone added — still loads cleanly instead of resetting the companion.

---

## Build, test, run

Verified commands:

```sh
cargo build   --manifest-path src-tauri/Cargo.toml
cargo clippy  --manifest-path src-tauri/Cargo.toml --all-targets
cargo test    --manifest-path src-tauri/Cargo.toml   # 20 unit tests, all in-crate
```

> **Build the whole workspace, not just the app.** `--manifest-path
> src-tauri/Cargo.toml` compiles only the `pixelpal` package; the two `cli/`
> binaries (`pixelpal-emit`, `pixelpal-mcp`) are separate workspace members and
> are silently left stale. Use `cargo build --workspace` from the repo root when
> you touch either of them, or you will test yesterday's shim.


Those three target the app crate only. To include `pixelpal-emit` and
`pixelpal-mcp`, run the same commands from the repo root with `--workspace`
instead of `--manifest-path`. Note that the app needs both sibling binaries built
alongside it for `install_hooks` / `install_mcp` to find them.

From the repo root:

```sh
pnpm install     # once
pnpm dev         # tauri dev — runs the overlay (Ctrl+C to stop)
pnpm build       # tauri build — .app + .dmg
```

The app is dock-less, so in dev the only in-app quit is the tray menu's **Quit
PixelPal** (or ⌘Q from it). ⌥⌘P toggles the overlay from anywhere.

The unit tests cover the parts where a mistake is expensive and a machine can
check it: the AppleScript the injector builds (escaping, bundle-id addressing,
the activation guard ordering, never targeting ourselves), the settings.json
merge (idempotence, preserving the user's own hooks, refusing malformed input),
the process-tree walk that finds `claude`, and the System Settings pane
allowlist. Permission dialogs, AX injection, the global key tap and anything
involving a real window are manual-test territory — milestone commit bodies carry
those steps.

Release profile (workspace root `Cargo.toml`, since profiles only apply there):
`lto`, `codegen-units = 1`, `opt-level = "s"`, `panic = "abort"`, `strip`. Size
matters for a menu-bar app; speed matters because `pixelpal-emit` runs on every
single Claude Code hook.

---

## Further reading

- `docs/ARCHITECTURE.md` — the decision log, milestone by milestone.
- `docs/HANDOFF-CLAUDE-CODE.md` — the original architecture brief and the *why*
  behind Tauri, the socket, hooks-vs-log-parsing, and the injection cascade.
- `docs/HANDOVER.md` — frame-level behaviour: state machine, timings, per-weapon
  rules, per-character voices.

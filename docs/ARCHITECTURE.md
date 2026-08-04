# PixelPal — Architecture

The build brief (`HANDOFF-CLAUDE-CODE.md`) carries the *why* behind every
top-level decision. This file carries those whys forward as they are actually
implemented, plus every ambiguity resolved during the build.

## M1 — overlay window + sprite runtime

### The overlay is one transparent window, larger than the pet

240×220 logical px, with the 128×128 sprite anchored bottom-centre. The extra
92 px of headroom is deliberate: speech bubbles (M2) and hover buttons (M5) draw
above the head, and growing the window later would move the pet under the user.

### Click-through is decided in Rust, by polling the cursor

`set_ignore_cursor_events(true)` stops the WebView receiving mouse events *at
all*, so a WebView-side hit-test can never notice the cursor coming back — it
would latch off permanently. Instead:

1. the frontend recomputes the sprite's **opaque bounding box** from canvas alpha
   after every 150 ms paint and reports it via `set_hit_rect`;
2. a ~30 Hz Rust loop compares the global cursor position against that box and
   toggles `set_ignore_cursor_events` only when the answer changes.

The hit-rect is the sprite's silhouette, not the window rectangle, so the pet
never eats a click meant for real work. Every window/AppKit call is marshalled
onto the main thread via `run_on_main_thread` — those APIs are main-thread-only.

A `drag_lock` flag forces the window interactive for the duration of a drag, so
a fast pointer cannot outrun the window and drop the gesture.

### Drag is manual, not `startDragging()`

`startDragging()` hands the gesture to the OS, which means no 6 px threshold, no
`held` animation (M2), and no drop callback. Instead the frontend uses pointer
capture and computes the new window origin as `screenX - clientX`: with
`decorations: false` the viewport origin *is* the window origin, so no round-trip
to Rust is needed to learn where the window currently is.

Position is written to disk once, on drop — not on every pointer sample.

### state.json lives at the documented path, not Tauri's app-data dir

`~/Library/Application Support/PixelPal/state.json` is fixed by HANDOFF §6.
Tauri's `app_data_dir()` derives from the bundle identifier and would produce
`.../dev.pixelpal.app/`, making the documented path wrong. So the path is built
from `$HOME`. Writes go through a temp file + rename so a crash cannot leave a
truncated state file, and an unreadable state file falls back to defaults rather
than blocking boot — the pet must always come up.

A saved position that no longer lands on any connected monitor (external display
unplugged) is discarded in favour of the default corner, rather than stranding
the pet off-screen.

### The sprite renders at 128 px, not the demo's 112 px

The Design Guide requires `image-rendering: pixelated` at **integer multiples**
only. The chat demo's 112 px was a concession to its input-box layout; the
standalone overlay has no such constraint, so the 128 px canvas is displayed 1:1
and every authored pixel is exactly one screen pixel.

### The app icon is generated from sprites.js

`scripts/gen-icon.mjs` renders Suit Guy's idle pose through a ~20-line canvas
shim and a hand-rolled PNG encoder (Node's `zlib` only). No image dependency
enters the project, and the icon cannot drift from the character art.

### Dev-only right-click quit

The app is dock-less from M1 (`LSUIElement` + `ActivationPolicy::Accessory`), but
the tray menu does not exist until M2 — leaving debug builds with no way to quit
from inside the app. `is_debug` gates a right-click-to-quit affordance that
disappears in release builds. The WebView's own context menu is suppressed
either way; it has no place on a desktop pet.

### Capabilities stay minimal (M1)

All window mutation goes through PixelPal's own commands rather than the JS
window API, so the capability file needs `core:default` and nothing else. The
frontend uses `withGlobalTauri` instead of `@tauri-apps/api` imports, which keeps
the WebView bundler-free — `sprites.js` is dependency-free and stays that way.

## M2 — state machine + menu bar

### The machine owns *when*, the renderer owns *what*

`companion.js` draws a frame for a given mode; `machine.js` decides the mode.
Every timing in `machine.js` is a named constant carrying its spec value —
`IRR_RECOVER_MS = 1800`, `BREAK_LENGTH_MS = 4800`, quips every 9-25 s — because
those numbers *are* the character. `setMode()` deliberately does not paint: the
machine changes mode part-way through a tick and paints once at the end, so a
mode set mid-tick renders frame 0, matching the prototype's ordering exactly.

`setBusy`/`clearBusy` already exist for the hook events M3 will deliver, and
`noteKeystroke()` implements the keycap hop that M5's global key tap will drive.

### Every launch is a parachute drop

The prototype opens in `land`, and so does the overlay: the pet drops in, plays
its 7 ticks, and says its character's hello. Relaunching PixelPal should feel
like the pet arriving, not like a window appearing.

### Rust holds menu labels; JS holds the voice

`ui/characters.js` is the source of truth for everything the companion *says* —
hellos, quips, break lines, weapon scare/hit lines — copied verbatim from the
handover. `tray.rs` duplicates only what a menu label needs (display name, stat,
level). Rust never speaks for the pet, so the two copies cannot drift in any way
the user would hear.

### The STRONG SUIT bar is generated from `lvl`

HANDOVER §2 renders dog and desi's bars with `▎` and everyone else's with `▮`.
Read literally that would give two characters a different glyph for the same
five-of-five rating, which reads as a document artifact rather than intent — so
the bar is generated as `▮ × lvl` + `▯ × (5 - lvl)`. This reproduces the table
exactly for suit, thot, cat (`▮▮▮▮▮`) and nerd (`▮▮▮▮▯`).

### Tray faces are embedded, not loaded

`scripts/gen-icon.mjs --tray` crops a 22×22-cell window around each character's
head and renders it at cell = 2, producing exactly the 44×44 physical pixels
macOS wants for a 22 pt menu-bar icon — authored pixels at 1:1, never resampled.
The six faces are `include_bytes!`'d into the binary so switching the tray icon
cannot fail on a runtime path lookup. The crop uses a copy of sprites.js's
unexported `HEADTOP` map, which is safe precisely because the sprite library is
frozen by contract.

### The tray menu is kept honest

The menu is stored in Tauri state so changes made *outside* the menu can sync it:
⌥⌘P re-ticks "Show PixelPal", and picking a character unticks its siblings. A
checkbox that disagrees with the app is worse than no checkbox.

### Weapons are armable in M2, not usable

The tray's "Arm weapon" submenu drives the real arming path — `scared` loop, the
per-weapon scare line, 5 s auto-disarm — because all of that is mode-machine
behaviour that belongs to M2. The strike itself (prompt injection, the gun's
50/50, effort re-rolls) is M5 and is deliberately absent: `poke()` returns
`true` for "this was a strike" and does nothing else yet.

## M3 — Claude Code hooks integration

### One socket, JSON lines

Hooks, the MCP server (M4) and the tray all need to poke the same state machine.
A single append-only stream on `/tmp/pixelpal.sock` keeps ordering sane and makes
the running app debuggable from a terminal:

```sh
echo '{"event":"prompt"}' | nc -U /tmp/pixelpal.sock
```

`/tmp` is world-writable, so the socket is chmod 0600 — otherwise any local user
could drive your companion. A socket left behind by a crash is cleared before
binding, since otherwise `bind()` would fail with EADDRINUSE forever.

### The shim's job is to get out of the way

`pixelpal-emit` runs on *every* hook, so it is std + serde_json, no async
runtime, no Tauri. Measured at **2.75 ms** per invocation against a 2.1 ms bare
`/usr/bin/true` baseline on an M4 Pro — about 0.65 ms of actual work, inside the
brief's 5 ms budget.

Its first rule is that it must never break a Claude session: missing socket,
missing app, malformed anything — it exits 0 in silence. A desktop pet is never
worth failing a hook over.

### Error detection reads the hook payload

HANDOFF §3a wants `freak` on an "error result detected", but Claude Code has no
error hook. So `tool_end` inspects the PostToolUse JSON on stdin and upgrades
itself to `error` when `tool_response.is_error` is true or
`tool_response.success` is false. Only explicit failure flags count — inferring
failure from stderr would have the pet panicking over harmless warnings. Reading
stdin is skipped when it is a terminal, or running the shim by hand would block
until Ctrl-D.

### `PreToolUse` matches only working tools

`Bash|Edit|Write`, not everything. Matching every tool would put the pet at its
laptop for trivia like `Read`, and `work` would stop meaning anything.

### settings.json is the user's file

Every install backs up to a timestamped sibling first, merges rather than
replaces, and is identified by the `pixelpal-emit` marker so it can be removed
again exactly. Installing three times leaves one copy; a user's own `Stop` hook
survives alongside ours; a settings file we cannot parse is refused rather than
clobbered. The merge is a pure function (`apply_hooks` / `strip_hooks`) precisely
so those guarantees are unit-tested rather than asserted.

The shim is copied to `~/.pixelpal/bin/pixelpal-emit` and hooks reference that
absolute path, so hooks keep working after `cargo clean` or a rebuild. Both tray
actions are confirmed first, because this is not our file to edit.

### `celebrate` reuses `irr`

`sprites.js` is frozen and has no celebrate loop. HANDOFF §4 already sanctions
reusing "`irr`-style arm raise" for the jump/wave, so `done` does the same. The
confetti that really sells a celebration is M6/M7's job. `CELEBRATE_MS` and
`PANIC_MS` are the one pair of timings not fixed by HANDOVER — the chat demo
paces these by reply length, which the overlay has no equivalent of — so they
are tuned to read clearly at the 150 ms tick.

## M4 — MCP server

### Hand-rolled JSON-RPC, not a framework

`pixelpal-mcp` is std + serde_json. The MCP surface it needs is `initialize`,
`tools/list`, `tools/call` and `ping`; an MCP framework would bring an async
runtime along for four methods. stdout carries protocol only — every diagnostic
goes to stderr, because one stray `println!` corrupts the stream and takes the
session's whole tool layer down with it.

`initialize` echoes the client's protocol revision when it is one we know, so a
client is never forced to downgrade.

### The bus learned to answer

Hooks are one-way, but `get_companion_status` needs a reply. A bus line is now
either an event (`{"event": …}`, forwarded to the overlay) or a query
(`{"query": "status"}`, answered with one JSON line on the same connection).
That keeps a single socket serving both directions rather than growing a second
channel.

### Status lives in Rust, the mode machine lives in the WebView

MCP asks Rust, but the modes are the frontend's. So the overlay pushes its mood
and armed weapon to Rust whenever they change (deduplicated, so it is one IPC
call per actual transition, not one per tick). Pokes and strikes are counted in
Rust because the counters are *deltas* — "since you last asked" — and reading
them clears them, which only works if one side owns them.

### Some tools are handled Rust-side

`switch_character` and `set_effort` change state the tray and state.json also
care about, so the bus applies them directly — `switch_character` goes through
the same path as the tray menu, which means the menu-bar face, the checkmark and
the persisted character all move together. Everything else is forwarded to the
overlay, which owns animation.

### `kill_session` lives in the MCP binary, and that is the point

A stdio MCP server is spawned *by* the session, so its parent process is the
`claude` process. Killing `parent_id()` needs no PID hunting and cannot pick the
wrong session when several are open. It is inert without `confirm: true`, and
uses `/bin/kill` rather than taking a libc dependency for one signal.

`set_effort` currently records the level and reports it through
`get_companion_status`; actually re-configuring a live session's model or effort
has no supported API, so the honest scope is that the pet knows the dial's
position and Claude can read it.

### Registration shells out to the CLI

`claude mcp add pixelpal --scope user` rather than editing Claude Code's config
file. Same reasoning as using hooks over log-parsing: the CLI owns that file's
shape. A GUI app's PATH does not include the usual shell locations, so the
`claude` binary is located by checking the known install paths directly.

## M5 — weapons (part 1: consoles, strike, injection)

### The consoles are their own window

The character console needs far more room than the pet's 240×220 overlay, and a
real window can take focus and keyboard input without the overlay giving up the
click-through behaviour that stops it eating clicks. One reusable window is
re-pointed at each console kind and parked beside the pet, preferring the left
because the pet usually lives near a screen edge.

Opening the info console *peeks* at the status rather than taking it: the poke
and strike counters are Claude's to consume via `get_companion_status`, and
merely looking at them must not quietly eat them.

### Hover buttons grow the hit-rect

The tool row sits above the sprite, outside its silhouette — so while it is
visible the reported hit-rect is the union of sprite, tools and armed chip.
Shrinking back when the cursor leaves is what lets the window become
click-through again.

### The injector is written to be read

It types into the user's terminal, so reviewers will look there first (HANDOFF's
open-source note). Hence: AppleScript `keystroke` rather than a page of CGEvent
calls, `tmux send-keys -l` so nothing in the prompt is interpreted as a key
name, and a cascade that degrades to the clipboard rather than failing silently.

tmux is preferred because it is the one path that identifies the target with
certainty — a named pane running `claude`, found by checking
`pane_current_command` and then walking each pane's process tree, since `claude`
is often a node process whose command name does not say so.

`kill_claude_session` (THE GUN) deliberately supports **only** the tmux path.
Without tmux we decline rather than guess at a `claude` process and risk killing
the wrong session; the MCP `kill_session` tool covers that case properly, because
there the session is the server's own parent. It also sends Ctrl-C twice — how
you stop Claude Code from the keyboard — rather than SIGKILLing the CLI out from
under itself.

### Consent is separate from preference

`injection_enabled` is a settings toggle. `injection_confirmed` is informed
consent, asked once before PixelPal ever types anything anywhere; the strike
still lands visually while it waits. THE GUN is different again: it confirms
*every single time*, because "you have already agreed once" is not a good reason
to end someone's session.

### Weapon prompts stay in one place

`strike` takes the prompt text from the frontend rather than keeping a copy in
Rust, so `ui/characters.js` remains the only place the companion's words live.
Rust decides only whether it may type, and how.

# PixelPal — Architecture

The build brief (`HANDOFF-CLAUDE-CODE.md`) carries the *why* behind every
top-level decision. This file carries those whys forward as they are actually
implemented, plus every ambiguity resolved during the build.

## How to read this document

This document is organised **by milestone** (M1 → M7, then a closing section on
bugs found in real use), in the order the app was built. It is a decision
record, not a reference manual: each section says *why* something was built the
way it was, not only *what* was built. Where the code and the reasoning ever
disagree, the reasoning is the part worth keeping — it is meant to survive
refactors, rewrites and file moves, so that a future change can be made knowing
which constraint it is about to trade away.

Read it top to bottom for the story of the app, or jump to a milestone for the
constraints that shaped one subsystem. The diagrams are illustrations of the
prose next to them; the prose is authoritative.

## Contents

- [System overview](#system-overview)
- [M1 — overlay window + sprite runtime](#m1--overlay-window--sprite-runtime)
- [M2 — state machine + menu bar](#m2--state-machine--menu-bar)
- [M3 — Claude Code hooks integration](#m3--claude-code-hooks-integration)
- [M4 — MCP server](#m4--mcp-server)
- [M5 — weapons (part 1: consoles, strike, injection)](#m5--weapons-part-1-consoles-strike-injection)
- [M5 — weapons (part 2: the global key tap)](#m5--weapons-part-2-the-global-key-tap)
- [M6 — notifications + retro SFX](#m6--notifications--retro-sfx)
- [M7 — onboarding: the hiring process](#m7--onboarding-the-hiring-process)
- [The whip, after real use](#the-whip-after-real-use)

## System overview

Three WebView windows sit on top of one Rust core. Everything that wants to
drive the pet — hooks, MCP, the tray — arrives on a single unix socket, and the
mode machine that decides what the pet does lives in the overlay's WebView.

```mermaid
flowchart LR
    CLI["Claude Code CLI"]
    EMIT["pixelpal-emit shim"]
    MCPB["pixelpal-mcp stdio server"]
    BUS["bus.rs — unix socket at /tmp/pixelpal.sock"]
    CORE["Rust core — state.rs, status.rs, tray.rs, overlay.rs, injector.rs, keytap.rs, notify.rs"]
    OVL["overlay window — companion.js, machine.js"]
    CON["console window — character, weapon, info"]
    ONB["onboarding window — the hiring process"]
    TERM["user terminal or tmux pane"]

    CLI -->|hook fires| EMIT
    EMIT -->|one JSON line, fire and forget| BUS
    CLI <-->|JSON-RPC over stdio| MCPB
    MCPB -->|tool call| BUS
    BUS -->|status reply| MCPB
    BUS <--> CORE
    CORE -->|Tauri events| OVL
    CORE --> CON
    CORE --> ONB
    OVL -->|hit rects, mood, armed, poke and strike counts| CORE
    CON --> CORE
    ONB --> CORE
    CORE -->|typed prompt, Ctrl-C| TERM
    TERM --- CLI
```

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

```mermaid
flowchart TD
    WHY["Why poll at all: once ignore-cursor-events is on,<br/>the WebView receives no mouse events,<br/>so it can never see the cursor come back"]

    PAINT["canvas paints, every 150 ms"] --> ALPHA["scan alpha for the opaque bounding box"]
    ALPHA --> CMD["set_hit_rects command"]
    CMD --> STATE["Interaction state in overlay.rs"]

    TICK["Rust poll loop, every 33 ms"] --> LOCK{"drag lock held?"}
    LOCK -->|yes| KEEP["window stays interactive"]
    LOCK -->|no| IN{"cursor inside any hit rect?"}
    STATE --> IN
    IN -->|yes| KEEP
    IN -->|no| IGN["window should ignore the cursor"]

    KEEP --> CH{"different from last tick?"}
    IGN --> CH
    CH -->|no| NOP["do nothing — no AppKit call"]
    CH -->|yes| SET["run_on_main_thread → set_ignore_cursor_events"]

    WHY -.-> TICK
```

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

### The app icon is a committed artwork file, not a rendered sprite

Until 0.2.0 `scripts/gen-icon.mjs` rendered Suit Guy's idle pose into the icon
source through a ~20-line canvas shim and a hand-rolled PNG encoder. It was
elegant and it looked wrong: a sprite pose is a bare character on transparency,
so at Finder, Dock and Launchpad sizes it read as a floating fragment with no
shape of its own.

0.2.0 replaced it with `src-tauri/icons/source-nerd-1024.png` — a hand-authored
1024x1024 RGBA artwork with the cream rounded-square background baked in. It is
the one asset in the repo that is a source rather than an output.
`scripts/gen-app-icon.mjs` hands it to `tauri icon` and prunes the Windows, iOS
and Android files that command emits unasked for.

Two properties were deliberate. **The icon ships inside the bundle:**
`icon.icns` is compiled into `PixelPal.app/Contents/Resources`, and because the
source is committed rather than referenced from one developer's disk, a `.dmg`
shows the same icon on every machine it is copied to. **The old path was removed
rather than disabled:** `gen-icon.mjs` is tray-only now and cannot write an app
icon source, so no future run can revert the shipped icon.
`src-tauri/tests/icon_bundle.rs` enforces both, pinning the source by CRC-32 and
length and asserting the `.icns` carries the full ic07/ic08/ic09/ic10 retina set.

The tray faces are still rendered from `sprites.js`, where drift from the
character art genuinely would be a bug — see "the menu-bar face" below. No image
dependency enters the project either way.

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

> **Still minimal, but no longer bare.** M5 added `dialog:allow-confirm`, the one
> plugin permission, for the confirmation THE GUN shows before it ends a session.
> The principle holds: a permission is added only when a specific feature cannot
> work without it.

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

The modes, and the edges that matter. Rare edges are elided: `held` is
reachable from any mode via a drag, `sleep` wakes on any input at all, and a
character switch re-enters `land` from anywhere.

```mermaid
stateDiagram-v2
    [*] --> land
    land --> idle: 7 ticks, then the hello line

    idle --> hop: keystroke
    hop --> idle: 900 ms without a key
    idle --> irr: two pokes inside 1300 ms
    irr --> idle: 1800 ms since the last poke
    idle --> break: idled 14-34 s
    break --> idle: after 4800 ms
    idle --> sleep: idled past sleepDelay
    sleep --> idle: any input
    idle --> held: drag begins
    held --> idle: dropped

    idle --> think: prompt
    think --> work: tool_start
    work --> think: tool_end
    think --> idle: done
    idle --> scared: weapon armed
    scared --> idle: disarmed, or 5 s auto-disarm

    idle --> dance: celebrate
    dance --> idle: after 2400 ms
    idle --> freak: error, or a landed strike
    freak --> idle: after 1200-1500 ms

    note right of idle
      idle here means the resting mode:
      the busy mode while Claude works,
      scared while a weapon is armed,
      otherwise idle. A one-shot hold
      outranks every idle behaviour.
    end note
```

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

`pnpm icon:tray` (`scripts/gen-icon.mjs --tray`) crops a 22×22-cell window around each character's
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

One hook, end to end:

```mermaid
sequenceDiagram
    participant CC as Claude Code
    participant EM as pixelpal-emit
    participant BUS as bus.rs
    participant APP as Tauri core
    participant MA as machine.js
    participant CO as companion.js

    CC->>EM: runs the hook command, payload on stdin
    EM->>EM: upgrade tool_end to error when the tool result says it failed
    EM->>BUS: one JSON line on the socket
    EM-->>CC: exits 0, about 2.75 ms, never fails the session
    BUS->>APP: forward as the hook Tauri event
    APP->>MA: applyHookEvent
    MA->>MA: setBusy, celebrate, attention or panic
    MA->>CO: setMode
    CO-->>CO: next 150 ms tick paints the new animation
```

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

> **Superseded in part.** `hooks.rs` now also installs `PostToolUseFailure` and
> `StopFailure` specs that emit `error` directly, so the payload sniffing above
> is the fallback rather than the primary mechanism — it still covers Claude Code
> builds that do not emit those events. The reasoning is unchanged; only which
> path fires first has moved.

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

> **Superseded.** `done` now plays `dance`, choreographed in `companion.js` from
> `irr`'s two *neutral* sway frames (0 and 2) plus a per-step bob — the anger
> marks live on frames 1 and 3, which it simply never asks for. The frozen-sprite
> principle is exactly the same; the result just reads as celebration rather than
> as the irritation pose. The set of hand-tuned timings has also grown beyond a
> pair: `STRUCK_MS` and `WAVE_MS` were tuned the same way.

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

```mermaid
sequenceDiagram
    participant CL as Claude
    participant MC as pixelpal-mcp
    participant BUS as bus.rs
    participant ST as Status, in Rust
    participant OV as overlay

    CL->>MC: tools/call say
    MC->>BUS: JSON line, event mcp
    alt switch_character or set_effort
        BUS->>ST: apply, and move tray icon plus state.json with it
    else every other tool
        BUS->>OV: forward to the mode machine
        OV-->>OV: animate
    end
    MC-->>CL: tool result

    Note over OV,ST: the overlay pushes mood and armed weapon<br/>to Rust on every change, deduplicated

    CL->>MC: tools/call get_companion_status
    MC->>BUS: JSON line, query status
    BUS->>ST: take — reading the delta counters clears them
    ST-->>BUS: mood, armed, effort, pokes and strikes since last asked
    BUS-->>MC: one JSON line back on the same connection
    MC-->>CL: tool result
```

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

The cascade, with what happens at each failure:

```mermaid
flowchart TD
    HIT["a strike lands"] --> GATE{"injection enabled<br/>and consent given?"}
    GATE -->|no| STOP["nothing is typed —<br/>the strike still plays visually"]
    GATE -->|yes| TMUX{"a tmux pane running claude?"}

    TMUX -->|found| SEND["tmux send-keys -l, then Enter"]
    SEND --> D1["delivered: tmux"]
    SEND -->|send fails| CLIP

    TMUX -->|no tmux, or no such pane| TGT{"a target app captured<br/>when the weapon was armed?"}
    TGT -->|none, or the target is PixelPal itself| CLIP
    TGT -->|yes| AX["activate by bundle id,<br/>assert it is frontmost,<br/>then keystroke and Return"]
    AX -->|frontmost check passes| D2["delivered: accessibility, named app"]
    AX -->|not frontmost, or permission refused| CLIP

    CLIP["copy the text to the clipboard"] --> D3["delivered: clipboard —<br/>the user is told to paste"]
```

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

## M5 — weapons (part 2: the global key tap)

### The tap is listen-only, opt-in, and fails loudly

The keystroke hop needs per-event fidelity, so it is a real `CGEventTap` rather
than AX polling — HANDOFF §3a is explicit that the per-event timing is what
sells the animation. Three consequences shaped `keytap.rs`:

- **It is off until asked for.** A pet that watches your keyboard has to be a
  choice, so `keytap_enabled` starts false and the tray explains what the tap
  does *before* macOS is asked for anything.
- **Failure is the permission check.** macOS gives no API for "do I have Input
  Monitoring"; it simply refuses to create the tap. So `start()` waits briefly
  on a channel: an immediate error means no permission, and a timeout means the
  run loop is up and spinning. That refusal is the only honest signal available,
  and it is surfaced to the user rather than swallowed.
- **It runs on its own run loop.** A tap must be serviced by a run loop, and
  servicing it on the main one would freeze the UI.

The handler reads *which* key was pressed and never what was written, and
nothing leaves the machine.

## M6 — notifications + retro SFX

### All four notification channels, with macOS as the authority on Focus

HANDOFF §4 asks for bubble, animation, sound and a native banner. The first
three are local to the overlay; the banner is handed to macOS, which is the only
thing that actually knows the user's Focus rules. PixelPal reads
`DoNotDisturb/DB/Assertions.json` as a *best-effort hint* to pull back its own
alert sound when a Focus mode is on — but it never uses that to suppress the
banner itself. Not knowing is the common case, and guessing wrong in the
suppressing direction loses the user a notification they asked for.

### Permission is requested on first use, not at launch

`notify::post` asks for authorization the first time something wants to notify.
A refusal is remembered by macOS, not by us, so there is no local "denied" flag
to drift out of date.

### Sounds are generated, not sampled

`scripts/gen-sounds.mjs` writes every `.wav` from a documented preset, so the
audio has the same property as the art: it is regenerable from source in the
repo, with no third-party asset licensing to track.

## M7 — onboarding: the hiring process

### The drop is the real pet, on the real desktop

The prototype fakes a desktop with a gradient and animates a canvas companion.
Here the thing that parachutes in is the actual overlay window. That is the
whole point of the step: before the user is asked to grant anything, they see
*where this lives on their own screen*. It also means the flow needs no
companion of its own — every beat is an instruction sent to the overlay over one
`pixelpal://onboarding` channel, in a `verb:payload` shape that keeps Rust a
plain string relay with no knowledge of the companion's vocabulary.

The whole hiring process. Steps marked *macOS prompt* are the ones where a real
system dialog appears; the rest touch only PixelPal's own files or the Claude
Code CLI.

```mermaid
flowchart TD
    BOOT["boot — checks the claude binary is installed<br/>before asking for anything"] --> DROP["drop — the real overlay parachutes<br/>onto the real desktop"]
    DROP --> CAST["casting call — pick a character"]
    CAST --> Q1["quest 1 — install hooks<br/>into ~/.claude/settings.json"]
    Q1 --> Q2["quest 2 — notifications<br/>macOS prompt"]
    Q2 --> Q3["quest 3 — accessibility and input monitoring<br/>macOS prompt, shown only once"]
    Q3 --> Q4["quest 4 — register the MCP server<br/>via claude mcp add"]
    Q4 --> SPAR["sparring — poke, arm, strike, drag<br/>against the real pet, in tutorial mode"]
    SPAR --> GRAD["graduation — summary assembled from<br/>what the quests actually did"]
    GRAD --> WALK["walk home to the saved corner"]
    WALK --> LAUNCH["optional: launch Claude Code in a terminal<br/>macOS Automation prompt"]
    LAUNCH --> DONE["onboarded = true in state.json"]

    Q2 -->|skipped or denied| Q3
    Q3 -->|skipped or denied| Q4
    ESC["Escape, from any step"] -.->|"closes the window, onboarded stays false, so it returns next launch"| BOOT
    GRAD -->|SKIP ALL| DONE
```

### The flow window is click-through, like the overlay

Onboarding covers the whole display so its cards can sit anywhere, but the
sparring lesson teaches poking, arming, striking and dragging *the real pet*
underneath it. So the window reuses `overlay.rs`'s cursor-polling
click-through, reporting the rects of whatever cards are currently visible.

This is why `Interaction` grew from one rect to a list, and why the two windows
each own an instance (`Interactions`, dispatched by window label): the flow's
clickable areas are genuinely disjoint — a card in the middle of the screen and
the step dots in a corner — and their union would swallow half the desktop.
Sparring against a mock pet would only ever teach the mock pet.

### The mock permission dialogs are gone

The prototype simulated macOS's dialogs because it could not show real ones. Now
macOS shows its own, so simulating a success would be a lie. Each quest runs the
real action and reports what really happened, including a fourth outcome the
prototype had no need for — `✗ denied`, distinct from `– skipped` — with an
OPEN SETTINGS button, because macOS shows its Accessibility prompt only once and
a second refusal is silent.

Accessibility cannot be queried without also being requested, so it is probed
with the most harmless System Events call there is. Accessibility and Input
Monitoring share one card because they buy one feature between them: the whip
typing into the terminal, and a bare W reaching the pet from another app.

### The graduation summary is assembled, not asserted

The prototype could end with "Hooks installed, MCP linked" unconditionally
because nothing was really installed. That line has to be true here, so it is
built from what the quests actually did — and names what is still pending, with
a pointer to the tray. Every quest is skippable and individually re-runnable
from the tray afterwards, so a skip costs nothing permanently.

### Sparring cannot have consequences

Tutorial mode makes two changes, both so a lesson cannot do damage: a strike is
played out locally instead of typing into the user's live Claude Code session
(HANDOFF §7 asks for a sandbox echo, not a live prompt), and the practice drag
is a rehearsal that is never written to state.json. "Drag me somewhere I look
employed" is a demonstration, not a decision about where the pet lives — which
is exactly what makes the walk home at graduation meaningful.

### The walk home and the pulse reuse what exists

`walk` borrows `land` frames 4–6, where the canopy is gone and the legs are
already moving, on the same principle as M2's `celebrate` — sprites.js stays
frozen, and choreography happens by choosing frames. The menu-bar pulse flips
the tray icon into template mode and back, so the character's colours drop out
and return without a second set of face assets.

### The flow is one-time by a flag, not by a marker file

`onboarded` lives in state.json beside everything else. Quitting mid-flow leaves
it false, so an interrupted hiring process resumes on the next launch rather
than being lost.

### Launching Claude Code is best-effort and says so

AppleScript's `do script` is the only way to put a command into a *new* terminal
session, and only Terminal and iTerm implement it. Those two are driven
directly; anything else falls back to Terminal, which every Mac has. The result
message names which app was used rather than silently doing something the user
did not expect, and a terminal that will not open is never a reason to fail
graduation.

### Hardening a window that owns the whole screen

The flow covers the display, sits above everything, has no title bar, and the
app has no dock icon. That combination means a wedged frontend is not a cosmetic
bug — it is a desktop the user cannot click. Four things guard it:

- **The boot screen starts hidden** and is revealed by JavaScript. A script that
  never boots therefore leaves a *transparent* window, not an opaque black one.
  The failure mode is "nothing happened", not "my screen went black".
- **Escape always ends the flow**, from any step, matching the console window.
- **A heartbeat and a watchdog.** The page pings once a second. After four
  seconds of silence Rust drops the flow's interactive regions — the cursor gets
  the screen back — and after fifteen it hides the window entirely, deliberately
  *without* marking onboarding complete, because a flow that died is one to
  retry rather than one to record as finished.
- **Finishing cannot fail.** `onboarding_finish` hides the window before it
  persists anything; a failed disk write is logged, never returned. A full disk
  is a reason to re-run the hiring process, never a reason to trap someone.

### The flow owns the pet while it is running

Quest 1 installs the hooks, so a Claude Code session in another window starts
pushing `think` / `work` / `session_start` events into the middle of the
paperwork. A pet that re-parachutes during quest 3, or looks busy when the card
says it should look nervous, reads as broken — so hook-driven animation is
suppressed for the duration of the flow. Notifications still go out; only the
animation defers.

### Sparring takes its keyboard focus back

Clicking the pet can hand key focus to the overlay, and the next exercise is
"press W". The system-wide key tap covers that from anywhere, but Input
Monitoring is the quest most likely to be skipped — so the flow re-focuses
itself after every sparring interaction, rate-limited so a refusal cannot become
a focus fight. Without this, skipping quest 3 could leave an exercise that is
silently impossible to complete.

### The walk home yields to the user

Grabbing the pet mid-stroll cancels the walk (`set_drag` sets the flag). Nothing
feels worse than a window fighting the cursor that is holding it. The animation
hold is capped just above the walk's own maximum, so a lost "arrived" event
costs a second of unresponsiveness rather than a minute.

### PixelPal requires Claude Code, not the Claude desktop app

The push half is hooks in `~/.claude/settings.json` — a Claude Code CLI feature
with no desktop-app equivalent — and the MCP server is registered by shelling
out to `claude mcp add`. The injector types into a terminal; `kill_session`
targets a tmux pane. None of that has meaning for the desktop app.

Someone with only the desktop app could otherwise complete the entire hiring
process, granting Accessibility and Input Monitoring on the way, and end up with
a pet that never reacts. So the boot screen checks for the `claude` binary and
says plainly what is missing *before* the first permission is requested.

### Handing off to the terminal is checked, not hoped

`launch_claude` locates the CLI first and scripts its absolute path, because a
GUI app's `PATH` is not the user's shell `PATH` — a bare `claude` is the classic
way this hand-off dies silently in a window the user has already stopped
watching. `TERM_PROGRAM` is unset entirely for a bundled `.app`, so a running
iTerm is preferred before falling back to Terminal. And because the first launch
also triggers a macOS Automation prompt, the countdown is cancellable from the
graduation card and the card says the prompt is coming.

### The pet moves out of the checklist's way

The sparring card sits in the bottom-left corner, so the flow parks the
companion in the bottom-right while it runs — otherwise a pet whose saved home
is on the left stands on top of the card the user is being asked to work
through. It is not persisted and does not go through the drag path, so the
user's real corner survives in state.json and is exactly what the walk home at
graduation returns to.

### The flow's page is loaded even when the flow is closed

Tauri creates the onboarding window at launch and merely hides it, so
`onboarding.js` is running for the entire life of the app whether or not anyone
is being onboarded. That produced a real bug: the page kept heartbeating, WebKit
throttles timers in hidden windows, the beats stopped, and the watchdog
"rescued" a window that had never been shown.

Two guards, because either alone is a half fix: the page does nothing at all
until it is activated, and the watchdog only ever watches a window that is
actually visible. The activation signal is the `onboarding-open` event *plus* a
direct visibility query at startup — on a fresh install the window is shown
during Rust's `setup`, which can beat the WebView to registering its listener,
and a missed event would leave the flow loaded but inert.

### Escape means "not now", not "never"

The flow takes keyboard focus and covers the screen, so a stray keypress lands
in it. When Escape marked onboarding complete, one accidental press retired the
hiring process permanently. Only graduating or explicitly choosing SKIP ALL
records it as done now; Escape closes the window and leaves it to return on the
next launch.

## The whip, after real use

Three bugs surfaced the first time someone used the weapons for real. All three
were in the seam between "the pet reacted" and "something happened".

### The strike types into a named app, not into "whatever is in front"

`keystroke` with no target goes to the frontmost application — and striking the
companion means *clicking* it, which can bring PixelPal forward. So the prompt
landed in PixelPal, or in whichever window happened to be forward, and never in
the session it was meant for. `osascript` exits 0 in that case, so the failure
reported itself as a success and the clipboard fallback never ran: the one path
that would have told the user something went wrong was unreachable.

Three changes, each load-bearing:

- **The target is captured when the weapon is armed**, not when it lands.
  Arming is usually a keypress made while looking at the terminal; the click
  that lands the strike is the event that steals focus. Arming from the tray
  (where we are frontmost) does not overwrite a good target with ourselves.
- **The target is a bundle identifier, not a name.** System Events reports an
  app's *process* name, which frequently is not a name AppleScript can resolve:
  Warp's process is called `stable`, and `tell application "stable"` fails with
  error -1728. `tell application id "dev.warp.Warp-Stable"` works.
- **The script proves the target came forward before typing.** It activates,
  then asserts the frontmost bundle id *is* the target, and errors out
  otherwise. Without a target the Accessibility step is skipped entirely rather
  than aimed at a guess. Either way the text reaches the clipboard, where the
  user can see it.

### Holding W walked through the whole weapon cycle

macOS delivers a fresh `KeyDown` for every auto-repeat tick, and the tap never
checked `KEYBOARD_EVENT_AUTOREPEAT` — so holding W quick-drew again and again:
whip, bat, slipper, gun, nerf. The tutorial's own instruction is "hold W", which
made this the easiest bug in the app to hit. Auto-repeats still drive the
keystroke hop (a held key is a busy keyboard); only the quick-draw ignores them.

Separately, W had *two* handlers — the overlay's own `keydown` and the global
tap — and a focused overlay ran both for one press, arming a weapon and then
cycling one past it. The tap now announces when it is running so the window's
handler can stand down, since the tap already covers this window too.

### A click with a little drift was silently a drag

The drag threshold was a flat 6 px of travel with no time component, so ordinary
trackpad drift during a click reclassified the press as a drag: `onPointerUp`
took the drag branch and the strike simply never happened. Now a large movement
is a drag immediately, and a small one only counts once the pointer has been
held long enough to mean it.

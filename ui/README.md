# `ui/` — the frontend

Everything PixelPal draws lives here: three WebView windows, one sprite library,
one mode machine. It is **vanilla ES modules, HTML canvas and CSS** — no React,
no bundler, no `node_modules` at runtime, no build step. The files in this
directory are served to the WebView exactly as they are committed.

That is a deliberate constraint, not an accident of scaffolding:

- **`sprites.js` is dependency-free and must stay that way.** It is the design
  team's deliverable and the generative source of every PNG in
  `design-assets/`. A framework or a bundler would mean porting it, and porting
  it means the shipped pet stops being pixel-identical to the reference art.
- **Zero porting risk.** Tauri v2 was chosen (see `docs/HANDOFF-CLAUDE-CODE.md`)
  precisely so `sprites.js` runs *verbatim* in a WebView. It only ever touches
  `ctx.fillStyle` and `ctx.fillRect`, so the same file also runs under a ~20-line
  canvas shim in Node (`scripts/gen-icon.mjs`).
- **No `@tauri-apps/api` imports either.** The app runs with `withGlobalTauri`,
  so the frontend reaches Rust through `window.__TAURI__.core.invoke` and
  `window.__TAURI__.event.listen`. That is what keeps the WebView bundler-free.

---

## `sprites.js` is FROZEN — never modify it

`ui/sprites.js` ships from design unchanged. Do not edit it, reformat it, lint
it, or "fix" its style. If a new pose is needed, choreograph it from existing
frames (see [Choreographed modes](#choreographed-modes-dance-and-walk)) rather
than adding a drawing routine.

`docs/reference/sprites.js` is a byte-identical copy kept so the reference HTML
pages open standalone. If `ui/sprites.js` ever legitimately changes, that copy
must be re-synced.

### Exported API

| Call | What it draws |
|---|---|
| `drawFrame(ctx, who, id, i, cell)` | One animation frame. `who ∈ {suit, thot, nerd, cat, dog, desi}`, `id` is an animation name, `i ∈ 0..5`. |
| `drawIdle(ctx, who, blink, cell)` | The static idle pose; `blink = true` closes the eyes for that frame. |
| `drawHero(ctx, who)` | A 512×128 banner (radial glow + the body at `cell = 2`, offset `ox: 96, oy: 3`). Takes no `cell`. |
| `drawWeapon(ctx, kind, cell)` | Weapon art on a 32×32 grid. `kind ∈ {whip, bat, slipper, gun, nerf}`. |
| `drawWhipLash(ctx, frame, cell)` | The whip-crack physics lash, 6 frames on a 32×32 grid (`frame` is clamped to 5). |
| `drawIcon(ctx, 'swap'\|'weapon'\|'info', cell)` | The 16×16 UI icons used by the hover buttons. |

Body functions (`manBody`, `thotBody`, `nerdBody`, `catBody`, `dogBody`,
`desiBody`) are also exported and share one option API, which is what lets the
library's internal `frame()` choreograph all six characters identically.

Valid `id` values for `drawFrame` (the ten animations implemented in `frame()`):
`land`, `think`, `work`, `irr`, `scared`, `freak`, `sleep`, `held`, `break`,
`hop`. Every one is 6 frames.

### The grid

Sprites are authored on a **64×64 cell grid**. The overlay renders at
`cell = 2` onto a **128×128** canvas displayed 1:1 with
`image-rendering: pixelated`, so one authored pixel is exactly one screen pixel
— the Design Guide's "integer multiples only" rule. Feet anchor at **rows
54–57**, so every character shares a baseline and the same choreography works
for all six.

Other `cell` values in use: `1` for the 64 px character previews in the console
and casting call, `2` for weapon cards (32-grid × 2 = 64 px), `4` for the lash
overlay, `14` for the 1024 px app-icon source.

`P`, the palette object at the top of `sprites.js`, is the single source of
colour truth for everything pixel-art in the project.

---

## File by file

| File | Owns |
|---|---|
| `sprites.js` | **FROZEN.** All pixel art: bodies, animations, weapons, lash, icons, palette `P`. |
| `companion.js` | The sprite runtime. Owns the 150 ms `TICK_MS`, the current mode and frame counter, `paint()` (which frame to ask `sprites.js` for), the two choreographed modes, and `opaqueBounds()` — the alpha-derived hit-rect. |
| `machine.js` | The mode machine. Owns *when*: every timing constant from `docs/HANDOVER.md`, poke/irritation, breaks, quips, sleep, arming/disarming, strikes, and the `applyHookEvent` / `applyMcpCall` entry points. |
| `characters.js` | Data only. `CHARACTER_KEYS`, `CHARACTERS` (name, desc, hobbies, hello, stat, lvl, breakSay), `QUIPS`, `WEAPON_KEYS`, `WEAPONS` (name, flavor, scare, hit, prompt, mult, delay), `EFFORTS`. **The single place the companion's words live.** |
| `bubble.js` | The speech bubble element plus `BUBBLE_MS = 2200` and `QUIP_MS = 2600`. |
| `sfx.js` | WebAudio playback: `SOUNDS`, one-shot `play()`, the retriggered keyboard clatter, the snore loop, master mute, and `SILENT_SFX` so callers never branch. Seeds, presets and triggers are documented in [`sounds/GENERATE.md`](../sounds/GENERATE.md). |
| `main.js` | Overlay entry point. Boots companion + machine + sfx, pushes the hit-rect and mood to Rust, implements drag-to-move, the strike and its consequences, native notifications, quick-draw, and the onboarding instruction channel. |
| `index.html` / `style.css` | The overlay window: transparent stage, 128×128 sprite canvas, bubble, hover tool row, armed chip, lash canvas, `WHACK!` overlay. |
| `console.js` / `console.html` / `console.css` | The retro console window: character select, weapon select, system info. |
| `onboarding.js` / `onboarding.html` / `onboarding.css` | "THE HIRING PROCESS" — boot, drop, casting call, four permission quests, sparring checklist, graduation. |
| `sfx/*.wav` | Ten generated sound effects. Generated, not sourced — never hand-edit. See [`sounds/GENERATE.md`](../sounds/GENERATE.md). |

---

## The three windows

| Window | Entry | Shape |
|---|---|---|
| **Overlay** | `index.html` + `main.js` | 240×220 transparent, always-on-top, dock-less. The pet itself. |
| **Console** | `console.html` + `console.js` | A normal focusable window. Closes on `[X]`, `Escape`, or blur. |
| **Onboarding** | `onboarding.html` + `onboarding.js` | Covers the whole display but paints almost none of it — the desktop and the *real* pet stay visible underneath. |

The console is a separate window on purpose: the character console needs more
room than the pet's 240×220 window, and a real window can take focus and
keyboard input without the overlay giving up its click-through behaviour.

### Click-through and hit-rects

The overlay and the onboarding window are click-through **except** over the
regions they report to Rust:

- **Overlay** — `main.js` recomputes `companion.opaqueBounds()` (the sprite's
  opaque silhouette, from canvas alpha) every tick and sends the union of the
  sprite box, the tool row while hovering, and the armed chip while armed via
  `set_hit_rect`. It skips sends that moved less than `HIT_RECT_EPSILON = 0.5` px.
- **Onboarding** — every visible element carrying `class="hit"` is measured and
  sent as a *list* via `set_hit_rects`, re-measured on a 150 ms interval. A list
  rather than a union because the regions are genuinely disjoint (a card in the
  middle of the screen, the step dots in a corner). It also sends a 1 s
  heartbeat; if those stop, Rust releases the cursor and closes the window.

A non-empty hit-rect is also the best non-visual proof the canvas actually
painted opaque pixels — useful because screen capture cannot see the overlay in
this environment (see the root `CLAUDE.md`).

<!-- GIF: docs/media/hit-rect.gif — 600x400, ~6s. Cursor crossing the transparent overlay, clicking through to the app underneath, then catching on the sprite silhouette. -->
> _[ GIF placeholder: click-through everywhere except the pet's silhouette ]_

---

## The mode machine

One master tick every **150 ms** (`TICK_MS` in `companion.js`) advances the
frame, runs transitions, and paints once. `machine.js` decides *when*;
`companion.js` decides *what*. `setMode()` deliberately does not paint — the
machine may change mode part-way through a tick and paints once at the end, so a
mode set mid-tick renders frame 0.

All timings below are read out of `machine.js` / `companion.js` constants.

| Mode | Trigger | Duration / exit |
|---|---|---|
| `land` | App launch, `session_start` hook, character switch, onboarding `drop`/`land` | `LAND_TICKS = 7` ticks, then `idle` + the character's `hello`. Frame clamped to 5 so it holds its last pose. |
| `idle` | The resting mode when not busy and not armed | Static pose; blinks for one tick every `BLINK_PERIOD = 16` ticks (~2.4 s). |
| `think` | `prompt` and `tool_end` hooks; `set_mood('think')` | Sticky — held until another event moves it. |
| `work` | `tool_start` hook; `set_mood('work')` | Sticky. Runs the keyboard clatter for as long as it lasts. |
| `irr` | `POKES_TO_IRRITATE = 2` pokes within `POKE_WINDOW_MS = 1300` | Recovers `IRR_RECOVER_MS = 1800` after the last poke → "…forgiven". Also reused as the notification wave: `attention()` holds `irr` for `WAVE_MS = 900`. |
| `scared` | A weapon is armed (per-weapon scare line); the settled state after `attention()` | Weapons auto-disarm after `DISARM_MS = 5000` (timer resets on a strike) → "phew… it's gone." |
| `freak` | A landed strike, and the `error` hook | `STRUCK_MS = 1500` for a strike, `PANIC_MS = 1200` for a panic. Runs the clatter. |
| `sleep` | Idle, not busy, not armed, no activity for `sleepDelayMs` (`DEFAULT_SLEEP_DELAY_MS = 25000`) | "zzz…" with `ms = 0`, i.e. a bubble that never auto-clears. Any key or click wakes it. Snore loop runs throughout. |
| `held` | A drag passes the threshold in `main.js` (`DRAG_THRESHOLD_PX = 6`, and either `DRAG_SLOP_PX = 16` of travel or `DRAG_DWELL_MS = 160` held) → "ow ow ow" | Until drop → resting mode + "ow. RUDE." |
| `break` | While idle, not busy/armed, past `nextBreakAt` and idle for more than `BREAK_MIN_IDLE_MS = 4000` | `BREAK_LENGTH_MS = 4800`, then the next gap is `BREAK_MIN_GAP_MS = 14000` + up to `BREAK_GAP_JITTER_MS = 20000` (so every 14–34 s). First possible break at boot + `FIRST_BREAK_DELAY_MS = 14000`. |
| `hop` | Every keystroke while `idle`/`hop` and not busy/armed (delivered by the global key tap) | Back to `idle` `HOP_RELEASE_MS = 900` after the last key. |
| `dance` | `celebrate()` — the `done` hook, MCP `celebrate`, `set_mood('celebrate')`, onboarding graduation | Held `CELEBRATE_MS = 2400`. **Choreographed, not a sprite animation.** |
| `walk` | The onboarding `walk` step only (the walk home to the saved corner) | Held `WALK_HOLD_MS = 4000` as a safety ceiling; normally ended early by the `arrived` step. **Choreographed.** |

Idle quips: while `idle`, not busy, not armed and with no bubble showing, a
random in-character line fires every `QUIP_MIN_GAP_MS = 9000` +
`QUIP_GAP_JITTER_MS = 16000` (9–25 s), first possible at boot +
`FIRST_QUIP_DELAY_MS = 8000`, shown for `QUIP_MS = 2600`.

`holdUntil` is the priority rule: while a one-shot (`dance`, `freak`, the
`attention` wave, `walk`) is running it owns the pet — no quips, no breaks, no
sleeping through your own celebration. When it expires the machine falls back to
`restingMode()`: `busyMode` if busy, else `scared` if armed, else `idle`.

### Choreographed modes: `dance` and `walk`

Neither is an animation in `sprites.js`, and neither ever will be — the library
is frozen. Both are assembled in `companion.js` by *selecting existing frames*:

- **`dance`** — `DANCE_STEPS` cycles `irr` frames **0** and **2**, which are the
  clean lean-left / lean-right poses with arms half-raised. The anger marks and
  the scowl dust live on frames 1 and 3, which are simply never requested. A
  per-step `lift` (0, 3, 1, 4 grid cells, applied via `ctx.translate`) turns the
  sway into a bob.
- **`walk`** — `WALK_FRAMES = [3, 4, 5]` cycles the last three `land` frames
  (HANDOFF §7 step 6 calls for "land frames 4–6 reused as steps"), where the
  canopy is gone and the legs are already moving under the body.

Nothing in the sprite library is modified: the code only chooses frames and
translates the canvas, which is exactly what the `drawFrame` API is for. Follow
the same discipline for any future pose.

<!-- GIF: docs/media/mode-machine.gif — 600x400, ~6s. The pet cycling idle → think → work → celebrate. -->
> _[ GIF placeholder: the mode machine in motion ]_

### State diagram

`idle` is drawn as the hub for readability; when Claude is busy the machine falls
back to `think`/`work` instead, and when a weapon is armed it falls back to
`scared`.

```mermaid
stateDiagram-v2
    [*] --> land: app launch
    land --> idle: 7 ticks + hello

    state "busy (hooks)" as busy {
        think --> work: tool_start
        work --> think: tool_end
    }

    idle --> think: prompt hook
    busy --> dance: done hook
    busy --> freak: error hook
    busy --> idle: mood idle

    idle --> hop: keystroke
    hop --> idle: 900 ms quiet

    idle --> irr: 2 pokes / 1.3 s
    irr --> idle: 1.8 s

    idle --> break: 14-34 s idle
    break --> idle: 4.8 s

    idle --> sleep: 25 s idle
    sleep --> idle: any input

    idle --> scared: weapon armed
    scared --> idle: auto-disarm 5 s
    scared --> freak: strike
    freak --> idle: 1.5 s

    idle --> held: drag
    held --> idle: drop

    idle --> dance: celebrate
    dance --> idle: 2.4 s

    idle --> walk: onboarding walk
    walk --> idle: arrived
```

### How a hook event becomes an animation

Hooks in `~/.claude/settings.json` run `pixelpal-emit <event>`, which writes one
JSON line to the unix socket at `/tmp/pixelpal.sock` and exits. Everything —
hooks, MCP, tray — funnels into that one append-only stream, so ordering stays
sane and a running app is debuggable with `nc -U /tmp/pixelpal.sock`.

```mermaid
flowchart LR
    hook["Claude Code hook<br/>SessionStart / PreToolUse / Stop"]
    emit["pixelpal-emit shim<br/>fire-and-forget"]
    sock["/tmp/pixelpal.sock"]
    bus["bus.rs<br/>event stream"]
    ev["emit 'pixelpal://hook'"]
    listener["main.js listener"]
    machine["machine.applyHookEvent"]
    comp["companion.setMode"]
    paint["paint() on the 150 ms tick"]
    canvas["drawFrame → canvas"]

    hook --> emit --> sock --> bus --> ev --> listener
    listener --> machine --> comp --> paint --> canvas
    listener --> notif["notify_native<br/>done / attention only"]
```

The event→animation map is `docs/HANDOFF-CLAUDE-CODE.md` §3a and is implemented
in `CompanionMachine.applyHookEvent`:

| Hook event | Reaction |
|---|---|
| `session_start` | clears busy, silently disarms, `land` + "incoming…" |
| `prompt` | `setBusy('think')` |
| `tool_start` | `setBusy('work')` |
| `tool_end` | `setBusy('think')` |
| `done` | `celebrate()` → `dance` |
| `attention` | `attention()` → `irr` wave, then sticky `scared` |
| `error` | `panic()` → `freak` |

Only `done` and `attention` also post a macOS notification (`main.js`
`announce()`). A banner per tool call would be unusable.

While onboarding is running, `main.js` suppresses the animation half of hook
events (the flow owns the pet) but still posts the banners.

---

## Adding a quip or a voice line

1. **Get the string from `docs/HANDOVER.md`.** Character voices, quips, panic
   lines, break lines and weapon auto-prompts (e.g.
   `WORK FASTER AND GIVE ME THE RESULT`) are **verbatim**. Do not paraphrase,
   sentence-case, or "improve" them — the lowercase and the punctuation are the
   joke.
2. **Put it in `ui/characters.js`, and only there.** That file is the single
   source of truth for everything the companion says. `src-tauri/src/tray.rs`
   duplicates only what a *menu label* needs (display name, stat, level); Rust
   never speaks for the pet, so the two copies cannot drift in any way a user
   would hear.
3. Quips live in `QUIPS[<character>]` — five per character today. Hellos and
   break lines are `CHARACTERS[<character>].hello` / `.breakSay`. Weapon scare
   and hit lines are `WEAPONS[<weapon>].scare` / `.hit`.
4. Anything shown through `machine.say()` is bubble text and inherits
   `BUBBLE_MS`; pass an explicit duration for anything longer-lived, and `0`
   for a bubble that must not auto-clear (that is how `sleep` holds "zzz…").

---

## Working on this directory

- `pnpm dev` runs the whole app (`tauri dev`); Ctrl+C in the terminal stops it.
- There is nothing to build or watch in `ui/` — reload the WebView and the new
  file is live.
- `pnpm sounds` regenerates `ui/sfx/*.wav`; `pnpm icon` regenerates the app icon
  from `sprites.js`.
- Keep new modules single-responsibility and dependency-free. If a change would
  need a package at runtime, it is the wrong change.

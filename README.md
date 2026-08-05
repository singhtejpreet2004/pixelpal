# PixelPal

**A pixel companion that lives on your macOS desktop and mirrors what Claude Code is doing in your terminal.**

[![License: MIT](https://img.shields.io/badge/license-MIT-E8734A.svg)](LICENSE)
[![Platform: macOS 11+](https://img.shields.io/badge/platform-macOS%2011%2B-3D3929.svg)](#requirements)
[![Built with Tauri v2](https://img.shields.io/badge/built%20with-Tauri%20v2-24C8DB.svg)](https://tauri.app)
[![Telemetry: none](https://img.shields.io/badge/telemetry-none-4C9A5A.svg)](#privacy--permissions)

<!-- GIF: docs/media/hero.gif — 900x560, ~8s. The money shot: pet idle on the desktop, a Claude Code session in a terminal behind it; prompt submitted → think, tool runs → work at the laptop, response finishes → celebrate. -->
> _[ GIF placeholder: the hero loop — a Claude Code session driving the pet ]_

---

## ⚠️ It needs Claude Code, the CLI. Not the Claude desktop app.

This is the one expectation to set before anything else.

PixelPal's push half is **hooks in `~/.claude/settings.json`** — a Claude Code CLI feature the desktop app has no equivalent of. The pull half registers an MCP server by shelling out to `claude mcp add`. The whip types into a terminal; `kill_session` targets a tmux pane. None of that has meaning for the desktop app.

If you only have the Claude desktop app, PixelPal will install, parachute in, look adorable — and never react to anything. The onboarding flow checks for the `claude` binary and tells you so *before* it asks for a single permission, but you should know going in.

**macOS only.** Menu-bar app, Accessibility, `CGEventTap`, `tmux`, `osascript` — there is no Windows or Linux path, and none is planned.

---

## What it is

A single always-on-top pixel pet that free-floats anywhere on your desktop (position persists across launches), watches your Claude Code session, and acts out what it sees. It mutters quips, takes cigarette / makeup / grooming / chai breaks, hops on a mechanical keycap while you type, falls asleep when you go quiet, and can be threatened with a whip to make Claude work faster.

Six characters, one at a time, switchable from the menu bar:

| Key | Name | | Strong suit |
|---|---|---|---|
| `suit` | **SUIT GUY** | middle management incarnate | ass licking ▮▮▮▮▮ |
| `thot` | **THOT CHICK** | unbothered, moisturized, in her lane | aesthetics ▮▮▮▮▮ |
| `nerd` | **NERD** | read the docs twice | tech ▮▮▮▮▯ |
| `cat` | **CAT** | a cat. tolerates you. | ignorance ▮▮▮▮▮ |
| `dog` | **DOG** | a dachshund. zero code review. | loyalty ▮▮▮▮▮ |
| `desi` | **DESI GIRL** | main-character energy in a red kurta | drama ▮▮▮▮▮ |

Every character has its own voice — hellos, idle quips, break lines, per-weapon scare lines, panic lines. All of it is authored text in [`ui/characters.js`](ui/characters.js), not generated.

### The two-way Claude Code integration

Both halves are required. Neither alone makes the pet feel alive.

**Hooks (push) — Claude's activity drives the animation.** Eight hook entries invoke a tiny `pixelpal-emit` shim that writes one JSON line to a unix socket and exits. Measured at ~2.75 ms per invocation on an M4 Pro against a 2.1 ms `/usr/bin/true` baseline — about 0.65 ms of actual work. It exits 0 in silence on every failure path, because a desktop pet is never worth failing a hook over.

| Claude Code hook | Event | Reaction |
|---|---|---|
| `SessionStart` | `session_start` | parachute `land` |
| `UserPromptSubmit` | `prompt` | `think` — lightbulb flicks on |
| `PreToolUse` (Bash/Edit/Write) | `tool_start` | `work` — typing at the laptop, coffee steam, sweat |
| `PostToolUse` | `tool_end` | back to `think` |
| `PostToolUse` with an error result | `error` | `freak` |
| `Stop` | `done` | celebrate + notification |
| `Notification` | `attention` | `scared` + wave + sound + macOS banner |
| _no events for a while_ | — | `sleep`, Zs and a book on the head |

**MCP (pull/act) — Claude deliberately addressing its own body.** A stdio server exposing `say`, `set_mood`, `notify`, `celebrate`, `switch_character`, `get_companion_status`, `set_effort` and `kill_session`. `get_companion_status` is how Claude finds out it was hit — it returns the current mood, the armed weapon, and pokes/strikes *since the last call*.

Ask Claude to `say` something and your pet says it. Whip the pet and Claude finds out next time it checks.

---

## Requirements

- **macOS 11 or newer** (Apple Silicon or Intel)
- **[Claude Code](https://claude.com/claude-code) — the CLI.** See the warning above.
- For building from source: Xcode Command Line Tools, [Rust](https://rustup.rs) 1.77+, Node 18+, and pnpm
- Optional but recommended: **tmux** — it is the only injection path that can identify your session with certainty

---

## Install

**→ Full step-by-step guide: [SETUP.md](SETUP.md)** — covers both installing the `.dmg` and building from source, plus what each permission buys and how to fix the common problems.

Two ways in. Installing the app takes two minutes; building from source takes about twenty the first time but skips the Gatekeeper warning entirely, because an app you compile yourself is never quarantined.

```bash
git clone https://github.com/singhtejpreet2004/pixelpal.git
cd pixelpal
pnpm install
pnpm build
```

The bundle lands in:

```
target/release/bundle/macos/PixelPal.app
target/release/bundle/dmg/
```

Drag `PixelPal.app` to `/Applications` and open it.

### First launch: Gatekeeper

**PixelPal is not code-signed or notarized yet.** macOS will refuse to open it on a double-click and tell you it cannot check the app for malicious software. That is expected, and it is a real warning — you are running a binary you compiled from source you can read.

To open it the first time: **right-click `PixelPal.app` → Open → Open**. macOS remembers the exception; every launch after that is a normal double-click.

The app *is* signed — with a self-signed certificate, which is free. Notarization is what removes the warning, and that needs a paid Apple Developer membership. See [docs/RELEASING.md](docs/RELEASING.md) for how builds are produced and signed.

### Running from source

```bash
pnpm dev          # tauri dev — hot-reloads the overlay; Ctrl+C to stop
```

The app is dock-less (`LSUIElement`) — no dock icon, no app menu. **Quit from the menu bar**: the tray icon is your character's face, and **Quit PixelPal** is at the bottom of its menu. Right-clicking the pet does nothing; the WebView context menu is suppressed.

---

## Quick start

1. **Launch PixelPal.** On a fresh install it runs **THE HIRING PROCESS** — a one-time onboarding flow (boot screen → live parachute drop onto your actual desktop → casting call → four permission quests → sparring lesson → graduation). Every quest is skippable and individually re-runnable from the tray afterwards.
2. **Quest 1 installs the hooks** into `~/.claude/settings.json` — merged, never replaced, with a timestamped backup taken first.
3. **Quest 4 registers the MCP server** with `claude mcp add pixelpal --scope user`.
4. **Start a Claude Code session** (graduation offers to open one for you). The pet parachutes in on `SessionStart` and starts mirroring.
5. **Hover the pet** → three pixel buttons appear: swap character, weapons, system info.
6. **Press W** (with the keyboard-aware toggle on) to quick-draw a weapon, then click the pet to strike.

If you skipped onboarding, everything is under the tray's **Claude Code** submenu: Install hooks…, Remove hooks, Install MCP server…, Run the hiring process again….

You can also drive the pet by hand — it is one socket and one JSON line:

```bash
echo '{"event":"prompt"}' | nc -U /tmp/pixelpal.sock
```

---

## Features

### The parachute drop

Every launch is an arrival, not a window appearing. The pet drops in under a canopy, plays its seven landing ticks, and says its character's hello. Character switches land too.

<!-- GIF: docs/media/parachute-drop.gif — 800x500, ~4s. The pet parachuting onto the desktop on session start, canopy detaching, feet planting, "reporting for duty." bubble. -->
> _[ GIF placeholder: the parachute drop ]_

### Weapons — and yes, the whip really types

Hover the pet or press **W** to arm one of five weapons. Arming makes the pet go `scared` with a per-weapon scare line; it auto-disarms after 5 seconds. Clicking an armed pet is a **strike**: WHACK, the `freak` animation (impact stars, flying papers, keyboard smoke), the SFX — and then the demand gets typed into your live Claude Code session and submitted.

| Weapon | What lands in your session |
|---|---|
| **THE WHIP** | `WORK FASTER AND GIVE ME THE RESULT` — with a 6-frame physics lash: coils → extends → cracks |
| **THE BAT** | `DO IT AGAIN. PROPERLY. RIGHT NOW.` |
| **THE SLIPPER** | `FINISH IT THIS INSTANT. DO NOT MAKE ME COME BACK THERE.` |
| **THE GUN** | 50/50 roll — a hit terminates the session, a miss re-rolls the effort level |
| **THE NERF** | always harmless: re-rolls the effort level (low / medium / high / MAXIMUM) |

The injector runs a cascade, in order: **tmux `send-keys`** to the pane actually running `claude` → **Accessibility keystroke** into the terminal captured when you armed → **clipboard fallback** with a "paste to whip" notification. It degrades honestly rather than failing silently. THE GUN supports the tmux path *only* — without tmux we decline rather than guess at a `claude` process and risk killing the wrong session.

Injection is a settings toggle (default on — it is the whole joke), gated behind a one-time informed-consent confirmation. THE GUN confirms **every single time**, because "you already agreed once" is not a good reason to end someone's session.

<!-- GIF: docs/media/whip-strike.gif — 800x500, ~6s. Press W → armed chip + scared loop → click the pet → whip lash frames + WHACK + freak animation → cut to the terminal where WORK FASTER AND GIVE ME THE RESULT appears and submits. -->
> _[ GIF placeholder: the whip strike, from quick-draw to the prompt landing in the terminal ]_

### Six characters, switchable live

Pick from the menu-bar **Character** submenu or the swap console. The new character parachutes in; the tray icon becomes their pixel face.

<!-- GIF: docs/media/character-switch.gif — 800x500, ~6s. Opening the swap console, cycling through all six characters with their STRONG SUIT stats, picking one, and watching it land while the menu-bar face changes. -->
> _[ GIF placeholder: character switching through the swap console ]_

### THE HIRING PROCESS

Onboarding is framed as employment paperwork, because people grant scary permissions when the reason is *demonstrated*, not described. The thing that parachutes in during the drop is the real overlay window on your real desktop — so before you are asked to grant anything, you see exactly where this lives. The sparring lesson has you poke, arm, strike and drag the actual pet; strikes in tutorial mode are played out locally and never touch your session, and the practice drag is never saved.

<!-- GIF: docs/media/hiring-process.gif — 900x560, ~10s. Boot screen "PRESS ANY KEY" → parachute drop → casting call → a permission quest card with the companion reacting → sparring checklist ticking off → confetti graduation and the walk home. -->
> _[ GIF placeholder: the hiring process, boot screen to graduation ]_

### Everything else

- **Eleven animation loops** per character — idle/blink, land, think, work, irr, scared, freak, sleep, held, break, hop — all at a 150 ms tick, all timings verbatim from the behavior spec
- **Keystroke hop:** while idle, every keystroke bounces the pet on a mechanical keycap with clack sparks; stops 900 ms after the last key
- **Breaks:** suit and nerd smoke, thot touches up in a compact mirror, cat grooms, dog chews a bone, desi takes chai — randomly, every ~14–34 s
- **Idle quips** every 9–25 s, five per character
- **Notifications on all four channels:** speech bubble + native macOS banner + attention animation + retro SFX, with Focus modes respected
- **Retro sound**, generated from documented jsfxr presets by `pnpm sounds` — see [`sounds/GENERATE.md`](sounds/GENERATE.md). No sampled audio, no licensing to track.
- **Global hotkey ⌥⌘P** summons and hides the pet
- **Drag it anywhere.** It dangles by its clothes (`held`, "ow ow ow") and remembers where you put it — and if that spot no longer lands on a connected monitor, it comes home to the default corner instead of stranding itself off-screen.

---

## Architecture at a glance

```mermaid
flowchart LR
  subgraph CC["Claude Code (CLI)"]
    H["hooks in<br/>~/.claude/settings.json"]
    M["MCP client"]
  end

  E["pixelpal-emit<br/>fire &amp; forget, ~2.75ms"]
  S["pixelpal-mcp<br/>stdio JSON-RPC"]
  BUS["event bus<br/>/tmp/pixelpal.sock<br/>JSON lines, 0600"]

  subgraph APP["PixelPal.app (Tauri v2)"]
    RUST["Rust core<br/>tray · state.json · injector<br/>notifier · key tap"]
    WV["WebView overlay<br/>sprites.js · state machine"]
  end

  T["your terminal<br/>tmux / AX / clipboard"]

  H --> E --> BUS
  M <--> S <--> BUS
  BUS --> RUST
  RUST <--> WV
  RUST -- "strike" --> T
```

Three ideas carry the whole design:

- **Tauri v2, not Electron or Swift.** `ui/sprites.js` ships from design and runs verbatim in the WebView — zero porting risk for the art — while Rust gives us a real MCP server, socket handling, and a ~10 MB binary instead of ~200 MB.
- **One socket, JSON lines.** Hooks, MCP and the tray all poke the same state machine. A single append-only stream keeps ordering sane and makes the running app debuggable with `nc -U`.
- **Click-through everywhere except the pet's silhouette.** The frontend recomputes the sprite's opaque bounding box from canvas alpha after every paint; a 30 Hz Rust loop toggles `set_ignore_cursor_events` when the cursor crosses it. The pet never eats a click meant for real work.

The full reasoning — every decision and every ambiguity resolved during the build — is in **[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)**.

---

## Configuration

Everything persists to `~/Library/Application Support/PixelPal/state.json`, written via temp-file-and-rename so a crash cannot truncate it:

```json
{
  "character": "nerd",
  "position": { "x": 1520.0, "y": 780.0 },
  "sound_muted": false,
  "injection_enabled": true,
  "injection_confirmed": false,
  "keytap_enabled": false,
  "onboarded": false
}
```

Delete the file to reset to a fresh install, or set `onboarded` to `false` to replay the hiring process.

### The tray menu

| Item | |
|---|---|
| **Show PixelPal** | summon/hide — same as ⌥⌘P |
| **Character** ▸ | all six, with their STRONG SUIT bars |
| **Arm weapon** ▸ | whip, bat, slipper, gun, nerf |
| **Claude Code** ▸ | Install / Reinstall / Remove hooks · Install MCP server · Run the hiring process again |
| **Mute sound** | master mute |
| **Keyboard-aware (hop + W quick-draw)** | the global key tap — off until you ask for it |
| **Launch at login** | |
| **Quit PixelPal** | ⌘Q |

---

## Privacy & permissions

**Zero telemetry.** PixelPal makes no network requests. Nothing about your sessions, keystrokes, prompts or usage leaves your machine — there is nowhere for it to go.

**Permissions are requested lazily, during onboarding, never at launch.** Every one is optional; skipping a quest greys out one feature and nothing else, and every quest is re-runnable from the tray later.

| Permission | What it buys | If you skip it |
|---|---|---|
| **Hooks** in `~/.claude/settings.json` | the pet reacts to your session at all | the pet still lives on your desktop, it just does not know what Claude is doing |
| **Notifications** | native macOS banners when Claude needs you | bubble + animation + sound still fire, no banner |
| **Accessibility** | the whip types the demand into your terminal | strikes fall back to the clipboard with a "paste to whip" notification |
| **Input Monitoring** | keystroke hop, and bare-W quick-draw from any app | arm weapons from the hover buttons or the tray instead |
| **MCP registration** | Claude can `say`, `set_mood`, `celebrate`, `notify`, `kill_session` | the push half still works; Claude just cannot address its body |

About the key tap specifically: it is **listen-only, opt-in, and off by default** (`keytap_enabled` starts `false`). The handler reads *which* key was pressed to time an animation and never what was written. Nothing is stored, and nothing leaves the machine. The tray explains what the tap does before macOS is asked for anything.

**Everything destructive ships behind a confirmation and a toggle.** Prompt injection asks for informed consent before PixelPal ever types anything anywhere, and can be switched off entirely. `kill_session` is inert without an explicit `confirm: true`, and THE GUN re-confirms on every single shot.

The injector is written to be read — AppleScript `keystroke` rather than a page of `CGEvent` calls, `tmux send-keys -l` so nothing in the prompt is interpreted as a key name. It types into your terminal, so reviewers will look at [`src-tauri/src/injector.rs`](src-tauri/src/injector.rs) first. Please do.

---

## Easter eggs

Some are in. Poke around.

| | |
|---|---|
| Type **"please"** in a prompt | A single approving nod, and rarely a "…thank you" |
| Claude reaches for **`rm -rf`** | The pet faints. Flat on its back, one leg twitching. |
| Your **100th prompt** | Confetti, and a longer victory dance |
| Once a day | The cat walks across the bottom of your screen — even if you didn't hire the cat |
| **Grab and shake** the pet | It drops pixel coins and asks you to stop |

### Specified, not built

`docs/HANDOFF-CLAUDE-CODE.md` §8 describes six more. They are not implemented,
and they are not forgotten — each needs artwork that does not exist yet, and
[`ui/sprites.js` is frozen](#uispritesjs-is-frozen), so adding them is a design
job before it is a coding one:

- **Konami code** → a golden "CEO" Suit Guy palette swap
- **Midnight coding** (00:00–05:00) → pyjama palette and double coffee steam
- **Friday 5 pm** → packs a pixel briefcase and walks off-screen, returns if you type
- **100th prompt party hat** — the confetti ships, the hat does not
- **Long inactivity** → the pet plays a tiny handheld game (a new 4-frame loop)
- **`git push --force`** → a tiny pixel helmet · **7-day streak** → a veteran mustache

Good first contributions, but open an issue first: the art has to be composed
from the existing sprite library rather than added to it.

---

## Status

Milestones **M1–M7 are complete** — overlay and sprite runtime, state machine and menu bar, hooks integration, MCP server, weapons and prompt injection, notifications and SFX, and the hiring process. **M8 (packaging, code signing, notarization, CI) is in progress**, which is why there is no downloadable release yet and why first launch needs the Gatekeeper bypass above.

Easter eggs from the build brief (Konami code, midnight pajamas, the Friday 5 pm walk-off) are specified but **not implemented**.

---

## Project layout

Every folder carries its own README with the detail for that layer.

| Folder | What lives there | |
|---|---|---|
| [`ui/`](ui/README.md) | The WebView frontend: sprite runtime, mode machine, the three windows | [README](ui/README.md) |
| [`src-tauri/`](src-tauri/README.md) | The Rust core: tray, overlay, socket bus, MCP, injector, key tap | [README](src-tauri/README.md) |
| [`cli/`](cli/README.md) | `pixelpal-emit` (hook shim) · `pixelpal-mcp` (MCP server) | [README](cli/README.md) |
| [`scripts/`](scripts/README.md) | `gen-app-icon.mjs`, `gen-icon.mjs`, `gen-sounds.mjs` — asset generators | [README](scripts/README.md) |
| [`docs/`](docs/README.md) | Specs, architecture record, prototypes, design reference | [README](docs/README.md) |
| — | Installing and first run, for anyone using it | [SETUP.md](SETUP.md) |
| — | Building, signing and shipping a release | [docs/RELEASING.md](docs/RELEASING.md) |
| [`design-assets/`](design-assets/README.md) | PNG exports of every sprite strip, weapon and icon | [README](design-assets/README.md) |
| [`sounds/`](sounds/GENERATE.md) | The preset and seed behind every `.wav` | [GENERATE.md](sounds/GENERATE.md) |

### `ui/sprites.js` is frozen

It is the generative source of every PNG in `design-assets/` and the six menu-bar faces. **Never modify it.** All rendering goes through its exports (`drawFrame`, `drawIdle`, `drawHero`, `drawWeapon`, `drawWhipLash`, `drawIcon`). New choreography happens by *choosing frames* — the celebrate loop and the walk home are both built that way, out of frames the library already had.

### Commands

```bash
pnpm install                                       # once
pnpm dev                                           # tauri dev
pnpm build                                         # .app + .dmg
pnpm icon                                          # regenerate the app icon set from the committed artwork
pnpm icon:tray                                     # regenerate the menu-bar faces from sprites.js
pnpm sounds                                        # regenerate every .wav from its documented preset
cargo test   --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets
```

---

## Contributing

Contributions are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md). Two rules worth knowing before you start:

1. **`ui/sprites.js` is never modified.** If you need a new pose, compose it from existing frames.
2. **Character voices are verbatim.** Quips, panic lines and weapon prompts come exactly as authored in [`docs/HANDOVER.md`](docs/HANDOVER.md). Do not paraphrase or "improve" them — they *are* the character.

Read [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) before touching the overlay, the injector, or the key tap. Each of those carries a why that is load-bearing.

---

## Credits & license

Sprite library, character design, sound presets and the behavior spec ship from the design handover — [`docs/HANDOVER.md`](docs/HANDOVER.md) and [`docs/HANDOFF-CLAUDE-CODE.md`](docs/HANDOFF-CLAUDE-CODE.md). Every visual and audio asset in this repo is generated from source that is also in this repo, so there is no third-party asset licensing to track.

Built with [Tauri v2](https://tauri.app). No frontend framework — the WebView runs vanilla JS and one canvas, because `sprites.js` is dependency-free and stays that way.

MIT — see [LICENSE](LICENSE).

---

_The pet is not liable for anything Claude does after being whipped._

# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

This repo builds **PixelPal**, a Tauri v2 macOS desktop-companion app: an always-on-top pixel pet that mirrors what Claude Code is doing in your terminal. Authoritative specs are `docs/HANDOFF-CLAUDE-CODE.md` (architecture), `docs/HANDOVER.md` (behavior), and `ui/sprites.js` (sprite library — use verbatim, never modify).

## Current state of the repo

This repo currently contains **only the design handover package** — no application code, no build system, no `package.json`, no Rust crate. There is nothing to build, lint, or test yet. The first implementation milestone (M1) has not been started.

```
docs/          HANDOFF-CLAUDE-CODE.md, HANDOVER.md, KICKOFF-PROMPT.md
docs/demo/     Self-contained HTML prototypes (chat + onboarding) — behavioral source of truth
docs/reference/ Design Guide, Suit Guy reference sheet, prototype .dc.html sources + their sprites.js/support.js copies
ui/sprites.js  The shipped sprite library (ES module, canvas 2D, zero deps)
design-assets/ PNG exports of every sprite strip, weapon, and icon (generated from sprites.js)
```

## Authoritative specs — read before writing any code

1. `docs/HANDOFF-CLAUDE-CODE.md` — architecture and the **why** behind every decision (Tauri choice, overlay click-through, unix-socket event bus, hooks-vs-log-parsing, injection cascade). Preserve those whys; they are meant to survive into `docs/ARCHITECTURE.md`.
2. `docs/HANDOVER.md` — frame-level behavior spec: state machine, exact timings, per-weapon rules, per-character voices/quips.
3. `docs/KICKOFF-PROMPT.md` — the milestone plan (M1–M8) with per-milestone definitions of done and commit-message prefixes.

`docs/demo/*.html` are working prototypes to match behavior against. **The chat window in the demo is a harness, not the product** — the shipped product is the floating avatar alone. Do not port the chat UI.

## Fixed technical decisions (do not substitute)

- **Tauri v2 + Rust backend.** Chosen so `ui/sprites.js` runs verbatim in the WebView with zero porting risk, ~10 MB binary, and a real Rust-side MCP server.
- **Vanilla JS/HTML canvas in the WebView.** No React or any framework — `sprites.js` is dependency-free and stays that way.
- MIT license, zero telemetry, permissions requested lazily during onboarding (never at launch).
- Anything destructive (`kill_session`, prompt injection) ships confirmation-on-first-use and a settings toggle.

## `ui/sprites.js` — never modify

It is the generative source of every PNG in `design-assets/`. All rendering must go through its exports:

- `drawFrame(ctx, who, id, i, cell)` — `who ∈ {suit, thot, nerd, cat, dog, desi}`, `id` is an animation name, `i ∈ 0..5`
- `drawIdle(ctx, who, blink, cell)`, `drawHero(ctx, who)` (512×128 banner)
- `drawWeapon(ctx, kind, cell)`, `drawWhipLash(ctx, frame, cell)`, `drawIcon(ctx, 'swap'|'weapon'|'info', cell)`

Sprite grid is 64×64 cells rendered at `cell = 2` onto a 128×128 canvas with `image-rendering: pixelated`; feet anchor at rows 54–57 so every character shares a baseline. Palette `P` at the top of the file is the single source of color truth. Body functions (`manBody`, `thotBody`, `nerdBody`, `catBody`, `dogBody`, `desiBody`) share one option API, which is what lets `frame()` choreograph all characters identically.

`docs/reference/sprites.js` is a byte-identical copy kept so the reference HTML pages open standalone. If `ui/sprites.js` ever changes, that copy must be re-synced.

## Two-directional Claude Code integration

Both halves are required — neither alone makes the pet feel alive:

- **Hooks (push):** Claude Code activity → animations. Hooks in `~/.claude/settings.json` invoke a `pixelpal-emit <event>` CLI shim that writes JSON lines to a unix socket (`/tmp/pixelpal.sock`) and exits (<5 ms, fire-and-forget). Event→animation map in HANDOFF §3a.
- **MCP (pull/act):** Claude deliberately addressing the pet — `say`, `set_mood`, `notify`, `celebrate`, `switch_character`, `get_companion_status`, `kill_session`, `set_effort`. Stdio binary bridged to the overlay over the same socket.

Everything — hooks, MCP, tray menu — funnels into one append-only event stream so ordering stays sane and the running app is debuggable with `nc -U /tmp/pixelpal.sock`.

## Strings are verbatim

Character voices, quips, panic lines, weapon auto-prompts (e.g. `WORK FASTER AND GIVE ME THE RESULT`), and all timings come **exactly** as written in `docs/HANDOVER.md`. Do not paraphrase or "improve" them.

## Commit conventions

Conventional commits, one logical change per commit; push after each milestone. Milestone commits use the subjects listed in `docs/KICKOFF-PROMPT.md` §2 (e.g. `feat: overlay window + sprite runtime`). Commit bodies note the manual test steps for the milestone, since much of this app (permission dialogs, AX injection, global key tap) cannot be covered by automated tests.

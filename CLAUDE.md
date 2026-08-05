# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

This repo builds **PixelPal**, a Tauri v2 macOS desktop-companion app: an always-on-top pixel pet that mirrors what Claude Code is doing in your terminal. Authoritative specs are `docs/HANDOFF-CLAUDE-CODE.md` (architecture), `docs/HANDOVER.md` (behavior), and `ui/sprites.js` (sprite library — use verbatim, never modify).

## Commands

```bash
pnpm install                 # once
pnpm dev                     # tauri dev — runs the overlay (Ctrl+C in the terminal to stop)
pnpm build                   # tauri build — .app + .dmg
pnpm icon                    # regenerate the app icon set from src-tauri/icons/source-nerd-1024.png
pnpm icon:tray               # regenerate the menu-bar faces from ui/sprites.js
cargo build   --manifest-path src-tauri/Cargo.toml
cargo clippy  --manifest-path src-tauri/Cargo.toml --all-targets
cargo test    --manifest-path src-tauri/Cargo.toml
```

> **Build the whole workspace, not just the app.** `--manifest-path
> src-tauri/Cargo.toml` compiles only the `pixelpal` package; the two `cli/`
> binaries (`pixelpal-emit`, `pixelpal-mcp`) are separate workspace members and
> are silently left stale. Use `cargo build --workspace` from the repo root when
> you touch either of them, or you will test yesterday's shim.


The app is dock-less (`LSUIElement` + `ActivationPolicy::Accessory`), so it has no
dock icon and no app menu: **quit from the tray** ("Quit PixelPal", ⌘Q while the
menu is open). Right-clicking the pet does nothing — the WebView context menu is
suppressed.

Three windows, all borderless and transparent: `overlay` (the pet), `console`
(the pixel consoles), `onboarding` (the hiring process, full-screen). The
overlay and onboarding windows are both click-through except where they report
hit-rects — see `overlay.rs`. Onboarding runs once on a fresh install
(`state.onboarded`) and is replayable from the tray.

## Environment constraint — screen capture is blind (read before verifying UI)

**Warp has not been restarted since Screen Recording + audio permissions were granted, so `screencapture` cannot see the PixelPal overlay window.** It captures the desktop and ordinary windows but silently omits the always-on-top overlay, which looks exactly like "the pet isn't rendering."

Consequences until Tejpreet has quit and reopened Warp:

- **Never conclude the overlay is broken from a screenshot.** A blank capture is expected and proves nothing.
- Verify the overlay through evidence that does not need the screen: Rust probes (`is_visible`, `outer_position`), the frontend's `set_hit_rect` calls (a non-empty hit-rect proves the canvas painted opaque pixels), and console/stderr output.
- Ask Tejpreet to confirm anything genuinely visual.

After the Warp restart, re-verify with a real capture: overlay visible bottom-right on first run, drag-to-move, position surviving a relaunch, and clicks passing through the transparent area to the app underneath.

## Repo layout

```
ui/            index.html, style.css, main.js (overlay entry), companion.js (sprite runtime),
               sprites.js (VERBATIM — never modify),
               console.html/js (pixel consoles), onboarding.html/js (the hiring process)
src-tauri/     Rust: lib.rs (commands + setup), overlay.rs (click-through hit-testing),
               state.rs (state.json persistence), onboarding.rs (the hiring process)
scripts/       gen-app-icon.mjs — app icon set from the committed source-nerd-1024.png artwork
               gen-icon.mjs — renders the menu-bar faces from sprites.js, zero deps
docs/          HANDOFF-CLAUDE-CODE.md, HANDOVER.md, KICKOFF-PROMPT.md, ARCHITECTURE.md
docs/demo/     Self-contained HTML prototypes (chat + onboarding) — behavioral source of truth
docs/reference/ Design Guide, Suit Guy reference sheet, prototype .dc.html sources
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

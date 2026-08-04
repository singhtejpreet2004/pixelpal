
# PIXEL PAL — Claude Code Kickoff Kit

## 1. Repo setup (do this once, ~10 minutes)

```bash
# prerequisites (macOS)
xcode-select --install                                  # compiler toolchain
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh   # Rust
brew install node pnpm gh                               # Node, pnpm, GitHub CLI
gh auth login                                           # authorize GitHub

# project skeleton
mkdir pixelpal && cd pixelpal
git init -b main
mkdir -p docs ui design-assets
# copy from the handover zip:
#   HANDOFF-CLAUDE-CODE.md, HANDOVER.md  -> docs/
#   sprites.js                            -> ui/sprites.js
#   design-assets/                        -> design-assets/
#   Pixel Pal Demo/                       -> docs/demo/   (reference prototypes)
git add -A && git commit -m "chore: import design handover package"
gh repo create pixelpal --private --source=. --push
```

Then start Claude Code in the repo root, on Opus:

```bash
claude
/model opus
```

Paste the prompt below. Let it run; it will commit and push as it goes. Review each milestone's commit before continuing if you want checkpoints — or let it run end to end.

---

## 2. THE PROMPT (copy everything between the lines)

---

You are building **PixelPal**, a production-quality macOS desktop-companion app, in this repo. This is a real product headed for open source — not a toy script.

**Authoritative specs — read all three BEFORE writing any code:**
- `docs/HANDOFF-CLAUDE-CODE.md` — architecture, integrations, onboarding, easter eggs (the build brief; every decision has a why — preserve those whys)
- `docs/HANDOVER.md` — exact behavior spec: state machine, timings, per-weapon rules, per-character voices
- `ui/sprites.js` — the complete sprite library. **Use verbatim. Never modify it.** All rendering goes through drawFrame/drawIdle/drawWeapon/drawWhipLash/drawIcon. Reference prototypes live in `docs/demo/` — match their behavior exactly.

**Stack (fixed, do not substitute):** Tauri v2 + Rust backend; vanilla JS/HTML canvas in the WebView (no React/frameworks — sprites.js is dependency-free and stays that way); MIT license; zero telemetry.

**Deliverables, in order. Each milestone = a working, committed state:**

M1 `feat: overlay window + sprite runtime` — transparent, borderless, always-on-top, all-Spaces overlay (no dock icon, LSUIElement) rendering a 128×128 canvas companion at 150ms tick with idle/blink; click-through everywhere EXCEPT the sprite hit-rect (toggle ignore_cursor_events on hover hit-test); drag to move, position persisted to `~/Library/Application Support/PixelPal/state.json`.

M2 `feat: state machine + menu bar` — port the full mode machine from docs/HANDOVER.md §3–4 (land/idle/think/work/irr/scared/freak/sleep/held/break/hop, speech bubbles, quips, breaks, all timings verbatim); tray menu: show/hide, character picker (6 characters with STRONG SUIT stats), weapon quick-arm, sound mute, launch-at-login, quit; global hotkey ⌥⌘P.

M3 `feat: claude code hooks integration` — `pixelpal-emit` CLI (<5ms, fire-and-forget) writing JSON lines to unix socket `/tmp/pixelpal.sock`; event→animation map per HANDOFF §3a; an `install-hooks` command that idempotently merges hook entries into `~/.claude/settings.json` (backup first).

M4 `feat: MCP server` — stdio MCP binary exposing say / set_mood / notify / celebrate / switch_character / get_companion_status / kill_session / set_effort per HANDOFF §3b, bridged to the overlay via the socket; register with `claude mcp add pixelpal`.

M5 `feat: weapons` — hover buttons (swap/weapon/info pixel consoles per the demo), W-key quick-draw/cycle, 5s auto-disarm, scared loop while armed; melee strike = freak + prompt injection (tmux send-keys → AX keystroke → clipboard fallback, per HANDOFF §3c, behind a settings toggle with first-strike confirmation); gun = 50/50 kill_session (confirm first use) / set_effort; nerf = set_effort. Keystroke hop via global event tap behind an Input Monitoring permission + toggle.

M6 `feat: notifications + retro SFX` — UNUserNotification + bubble + attention animation + sound, Focus-mode aware; jsfxr-generated .wav one-shots committed with a `sounds/GENERATE.md` documenting each preset seed.

M7 `feat: onboarding — the hiring process` — full-screen one-time flow matching `docs/demo/Pixel Pal Onboarding.html` exactly: boot screen → live parachute onto the real desktop → casting call (6 characters, stats) → 4 permission quests as diegetic paperwork (hooks, notifications, accessibility+input monitoring, MCP link) each skippable and re-runnable from settings → sparring tutorial (poke/W/strike/drag checklist) → confetti graduation → auto-launch `claude` in the user's terminal.

M8 `chore: open-source polish` — README with feature GIF placeholders + install; docs/ARCHITECTURE.md carrying over every "why" from the handoff; CONTRIBUTING.md; MIT LICENSE; GitHub Actions CI (fmt, clippy, build); `.dmg` build script with notarization notes.

**Working rules:**
- Conventional commits, one logical change per commit, push after every milestone. The history must read like a professional team built it.
- After each milestone run the app (`pnpm tauri dev`), fix what's broken BEFORE committing; note manual test steps in the commit body.
- All strings (character voices, quips, panic lines, weapon flavor) come verbatim from docs/HANDOVER.md — do not paraphrase them.
- Anything destructive (kill_session, prompt injection) ships default-confirmed and toggleable. Permissions are requested lazily, in onboarding, never at launch.
- Decide ambiguities yourself using the docs' stated whys; record each such decision in ARCHITECTURE.md. Do not stop to ask questions.
- Definition of done: fresh clone → `pnpm install && pnpm tauri dev` → onboarding runs → pet lands → `claude` session in tmux drives think/work/done animations → whip strike types the prompt into that session.

Begin with M1. Read the three spec files first.

---

## 3. Is Opus capable of this? (honest answer)

Yes — this project is squarely within Opus + Claude Code's range, with eyes open about where iteration happens:

- **Trivial for it:** M2, M6, M7, M8 — porting the state machine, UI, sounds, docs. The prototypes + spec make these transcription, not invention.
- **Solid but expect 1–2 fix rounds:** M1 (Tauri transparent/click-through overlay has macOS quirks — NSPanel behavior, Spaces), M3/M4 (sockets + MCP are well-trodden).
- **The genuinely fiddly 10%:** M5's AX keystroke injection and the global key tap — permission-gated APIs that can't be fully tested without you clicking macOS dialogs. Expect to be Opus's hands there: run it, grant, report back.

"One-shot" realistically means: one prompt, one continuous session, with you approving permissions and eyeballing each milestone commit — not zero human presence. That's the honest shape of it.

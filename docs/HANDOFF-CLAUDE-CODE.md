# PIXEL PAL — Claude Code Build Brief
### macOS desktop-companion app · handoff from the design team

> **Read this first:** the file `Claude Chat Prototype.dc.html` in this package is a **demo harness only**. The chat window, sidebar, and fake replies exist purely to demonstrate the companion's behaviors in a browser. **The real product is the avatar alone** — a floating desktop pet that reacts to live Claude Code sessions. Do not port the chat UI.

> **Design assets are complete — nothing external is needed:** `Design Guide.dc.html` (color book, font book, component specs, motion table), `design-assets/` (all sprite strips, weapons, icons as PNG), `Onboarding Prototype.dc.html` (a working, clickable prototype of §7 including the mock permission dialogs — build to match it).

**What ships from design, unchanged:** `sprites.js` (all 4 characters × 10 animations, weapons, whip-crack physics frames, UI icons — plain ES module, canvas 2D, zero dependencies) and `HANDOVER.md` (frame-level behavior spec: timings, state machine, per-weapon rules, quips, breaks). Treat both as the source of truth for anything visual.

---

## 1. Product definition

A single always-on-top pixel companion (Suit Guy / Thot Chick / Nerd / Cat / Dog / Desi Girl) that lives on the macOS desktop, free-floating and draggable anywhere (position persists). It mirrors what Claude Code is doing in your terminal, delivers Claude's notifications, talks back, takes cigarette/makeup/grooming breaks, mutters quips, and can be threatened with a whip to make Claude work faster. One companion at a time, switchable. Menu-bar app, no dock icon. Retro SFX. Eventually open-source — every architectural decision below carries its **why**, and code quality should assume public scrutiny (license: MIT suggested; no telemetry).

## 2. Architecture (with the whys)

```
┌─ menu-bar app (Tauri v2) ─────────────────────────────┐
│  overlay window (transparent, always-on-top,          │
│  ignores-mouse except sprite hit-rect)                 │
│  └─ WebView: index.html + sprites.js + state machine   │
│  Rust core:                                            │
│  ├─ MCP server  (stdio binary + local socket bridge)   │
│  ├─ event bus   (unix socket /tmp/pixelpal.sock)       │
│  ├─ hook shim   (pixelpal-emit CLI, <5ms, fire+forget) │
│  ├─ prompt injector (tmux send-keys → AX keystroke)    │
│  └─ persistence (position, character, settings, stats) │
└────────────────────────────────────────────────────────┘
        ▲ hooks (settings.json)        ▲ MCP (stdio)
   Claude Code session ────────────────┘
```

- **Tauri v2, not Electron/Swift.** *Why:* `sprites.js` and the state machine run verbatim in the WebView (zero porting risk of the design), binary is ~10 MB not ~200 MB, Rust side gives us a real MCP server and socket handling, and Tauri 2 supports transparent always-on-top NSPanel-style windows and menu-bar (tray) apps natively.
- **Overlay window:** borderless, transparent, `always_on_top`, visible on all Spaces (`NSWindowCollectionBehaviorCanJoinAllSpaces`), **click-through everywhere except the sprite's hit-rect** (toggle `set_ignore_cursor_events` based on hover hit-testing). *Why:* the pet must never steal clicks from real work; hit-rect-only interactivity is what makes an overlay feel native instead of annoying.
- **Event bus = one unix socket, JSON lines.** *Why:* hooks, MCP, and the menu bar all need to poke the same state machine; a single append-only event stream keeps ordering sane and makes the whole app debuggable with `nc -U`.

## 3. Claude Code integration

### 3a. Hooks → animations (all events, as approved)

Installed by onboarding into `~/.claude/settings.json`; each hook runs `pixelpal-emit <event>` (a tiny fire-and-forget CLI so hooks add no latency):

| Claude Code hook | Event | Companion reaction |
|---|---|---|
| `SessionStart` | `session_start` | parachute `land` |
| `UserPromptSubmit` | `prompt` | `think` (lightbulb) |
| `PreToolUse` (Bash/Edit/Write) | `tool_start` | `work` (laptop) |
| `PostToolUse` | `tool_end` | back to `think` |
| `Stop` (response finished) | `done` | `celebrate` + notification |
| `Notification` (permission needed / waiting) | `attention` | `scared` + wave + sound + macOS notification |
| error result detected | `error` | `freak` |
| no events for `sleepDelay` | — | `sleep` (local timer) |

**Keystroke hop:** while idle, every user keystroke makes the companion hop on a mechanical keycap (`hop` animation; continuous while typing, stops 900 ms after the last key). In the demo this listens to the input field; in the shipped overlay it needs a **global key event tap** — request Input Monitoring alongside the Accessibility quest in onboarding, and make it a settings toggle (some users won't want a key-aware pet). *Why a tap and not AX polling:* per-event fidelity is what sells the hop.

*Why hooks and not log-parsing:* hooks are Claude Code's supported extension surface; parsing terminal output is brittle and breaks with every CLI update.

### 3b. MCP server — "Claude can talk to its body"

Registered via `claude mcp add pixelpal ~/.pixelpal/bin/pixelpal-mcp`. Tools exposed:

| Tool | Effect |
|---|---|
| `say(text, seconds?)` | speech bubble from the avatar |
| `set_mood(mood)` | idle/think/work/sleep/irr/scared/celebrate |
| `notify(title, body, sound?)` | bubble + native macOS notification + jump/wave |
| `celebrate()` | confetti + task-done animation |
| `switch_character(who)` | suit/thot/nerd/cat (plays landing) |
| `get_companion_status()` | returns mood, pokes since last call, strikes, armed weapon — **this is how Claude finds out it was hit** |
| `kill_session(confirm)` | terminates the current `claude` process — invoked by THE GUN on a hit (SIGTERM to the session's process group; the pet plays scared → land when a new session starts) |
| `set_effort(level)` | low / medium / high / MAXIMUM — invoked by THE NERF and by gun misses; maps to the session's model/effort configuration |

*Why MCP + hooks, not one or the other:* hooks are push (Claude's activity → pet), MCP is pull/act (Claude deliberately addressing the pet). Both directions are needed for it to feel alive.

### 3c. The strike — approved behavior: really types the prompt

**Melee (whip / bat / slipper):**
When the user arms a weapon (hover buttons or **W**) and strikes the avatar:
1. WHACK + `freak` animation + SFX (local, instant);
2. the prompt injector types **`WORK FASTER AND GIVE ME THE RESULT`** (per-weapon variants per HANDOVER.md §5) into the live Claude Code session and submits it.

Injection strategy, in order: **tmux** (`send-keys` to the pane running `claude` — reliable, no permissions) → **Accessibility API keystroke** into the frontmost terminal (requires the AX permission requested during onboarding) → fallback: copy to clipboard + notification "paste to whip". *Why the cascade:* there is no supported API for injecting a user prompt into Claude Code; tmux is deterministic where available, AX covers everyone else, and the fallback keeps the feature honest instead of silently failing. Ship it behind a settings toggle (default ON, it's the whole joke) with a clear first-strike confirmation.

**Ranged:** THE GUN — 50/50 roll; a **hit** calls `kill_session` (the running `claude` process dies and its window closes — confirm on first use, this is destructive); a **miss** calls `set_effort` with a random new level. THE NERF always calls `set_effort` (harmless). Effort levels: low / medium / high / MAXIMUM.

## 4. Notifications (all four channels, as approved)

`notify` events trigger: speech bubble + native `UNUserNotification` + attention animation (jump/wave, `irr`-style arm raise reused) + retro SFX. Do-not-disturb aware. *Why all four:* the user chose all; but respect macOS Focus modes to stay a good citizen.

## 5. Sound — full retro SFX

Chiptune one-shots (jsfxr-generated, committed as small .wav): land-thud, bulb-ding, keyboard clatter loop (work/freak), whip crack, bat bonk, slipper slap, snore, quip blip, confetti fanfare, Zzz. Master mute in menu bar. *Why jsfxr:* license-clean, generatable in-repo (a `sounds/generate.md` documents every preset seed — open-source friendly).

## 6. Menu bar & app presence (as approved)

Tray icon (pixel face of current character): Show/Hide pet, character picker (with the STRONG SUIT stats from the prototype), weapon quick-arm, sound mute, "Launch at login", Settings, Quit. **Global hotkey ⌥⌘P** summons/hides the pet. No dock icon (`LSUIElement`). Position, character, settings persist in `~/Library/Application Support/PixelPal/state.json`.

## 7. Onboarding — "THE HIRING PROCESS" (make this great)

**A fully interactive prototype of this flow exists: `Onboarding Prototype.dc.html` — boot screen, live parachute drop, casting call, all three permission quests with mock macOS dialogs, sparring checklist, and graduation confetti. Build to match it.** The sequence:

1. **BOOT:** black screen, blinking `PIXEL PAL v1.0 — PRESS ANY KEY`, chiptune sting.
2. **THE DROP:** the chosen desktop location flashes a target; the companion **parachutes in live onto the user's actual desktop** (overlay window). Bubble: "reporting for duty."
3. **CASTING CALL:** pixel console popup (reuse SELECT CHARACTER design + stats/hobbies verbatim). Picking one plays its landing; the rejected ones sulk (irr frame 6).
4. **PERMISSION QUESTS** framed as employment paperwork, each a card the companion reacts to:
   - *"Let me watch the terminal"* → installs hooks (`pixelpal-emit` snippet shown, one-click). Companion puts on the work face.
   - *"Give me a voice"* → notification permission. It immediately abuses it: "testing. hi."
   - *"Let me type (for the whip)"* → Accessibility permission, companion visibly nervous (`scared` loop) while you grant it.
   - *"Install &amp; link the MCP server"* → runs `claude mcp add pixelpal …` so Claude can talk to its body (say / set_mood / notify / celebrate / kill_session / set_effort).
   Each grant = ding + checkmark; each skip = companion shrugs, feature greys out (all skippable, re-runnable from Settings).
5. **SPARRING LESSON:** interactive — "poke me twice" (irr), "hold W" (weapon console appears), "now hit me" (freak + demo strike into a sandbox echo, not a real session). "drag me somewhere I'll look employed."
6. **FIRST DAY:** it walks (land frames 4–6 reused as steps) to the saved corner, confetti, menu-bar icon pulses once — then **the Claude window opens automatically** (in the shipped app: launches/focuses the terminal with `claude`; in the demo bundle: auto-navigates to the chat demo after 5 s).

*Why this design:* every permission ask is diegetic — users grant scary permissions (AX!) when the reason is demonstrated, not described; and the tutorial teaches all five interactions without a wall of text.

## 8. Easter eggs (approved list + invented)

Approved: **Konami code** → secret character skin (suggest: golden "CEO" Suit Guy palette-swap); **midnight coding** (00:00–05:00) → pajama palette + double coffee steam; **Friday 5 pm** → packs a pixel briefcase and slowly walks off-screen, returns if you type; **100th prompt** → confetti party + party-hat pixel; **daily cat walk** → once/day the cat (even if not selected) walks across the bottom of the screen; **long inactivity** → it plays a tiny handheld game (new 4-frame loop, screen glow).
Invented, add these: **`rm -rf` seen in a tool call** → faints (flat on back, one leg twitch); **`git push --force`** → puts on a tiny pixel helmet; **7-day streak** → veteran mustache upgrade for any character; **grab and shake the pet violently** → drops pixel coins; **typing "please" in a prompt** → single approving nod + rare "…thank you" bubble.

## 9. Repo layout & milestones

```
pixelpal/
├─ src-tauri/            # Rust: tray, overlay, socket, MCP, injector, notifier
├─ ui/                   # index.html, sprites.js (verbatim), state.js, sfx/
├─ cli/pixelpal-emit/    # hook shim
├─ onboarding/           # hiring-process flow
├─ docs/ (HANDOVER.md, this file, ARCHITECTURE.md with the whys)
└─ LICENSE (MIT) · README with GIFs
```

**M1** overlay + sprites + drag/persist + menu bar · **M2** hooks → animations · **M3** MCP server · **M4** weapons + prompt injection · **M5** notifications + SFX · **M6** onboarding · **M7** easter eggs · **M8** notarized .dmg + open-source polish (CI, screenshots, contribution guide).

**Open-source care:** no telemetry, permissions requested lazily and explained, injector code conspicuously readable (it types text into the user's terminal — reviewers will look there first), all art/sound licenses documented.

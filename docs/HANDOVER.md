# Companion Chat — Design Handover

Design-team handover for the "Claude Companion Chat" prototype: a Claude-style desktop chat window with a pixel-art desk companion that reacts to how the user behaves.

**Deliverables**

| File | Purpose |
|---|---|
| `Claude Chat Prototype.dc.html` | The working prototype (source of truth for UX/behavior) |
| `Onboarding Prototype.dc.html` | Interactive prototype of the macOS onboarding ("The Hiring Process") incl. permission flows |
| `Design Guide.dc.html` | Color book, font book, component specs, motion table, asset index |
| `design-assets/` | 75 exported PNGs: 10 animation strips + idle + hero per character (×6), weapons, whip-crack frames, UI icons |
| `sprites.js` | Full pixel-sprite library — all characters, animations, weapons, icons (generative source of all PNGs) |
| `Suit Guy Reference Sheet.dc.html` | Frame-by-frame animation reference (Suit Guy, all 7 loops) |
| `HANDOFF-CLAUDE-CODE.md` | macOS app build brief (Tauri overlay, MCP server, hooks, easter eggs) |
| `Claude Companion Chat.html` | Self-contained offline build (shareable single file) |

---

## 1. Product overview

A desktop AI chat app (macOS-style window: traffic lights, sidebar, cream Claude aesthetic — nothing pixelated except the companion and its game-console popups). A 112×112 px pixel companion stands on the top edge of the chat input box and acts out the session's state. The user can talk to it, annoy it, scare it, hit it, drag it around, and swap it for other characters.

## 2. Characters

All sprites live in `sprites.js`, drawn on a **64×64 cell grid** rendered at cell size 2 onto a 128×128 canvas (`image-rendering: pixelated`). Feet anchor at rows 54–57 so every character stands on the same baseline.

| Key | Name | Description | Hobbies | Strong suit (shown ONLY in the character-select popup) |
|---|---|---|---|---|
| `suit` | SUIT GUY | Middle management incarnate | speed-typing, mustache wax, TPS reports | ass licking ▮▮▮▮▮ |
| `thot` | THOT CHICK | Unbothered, moisturized, in her lane | selfies, drama, breaking hearts | aesthetics ▮▮▮▮▮ |
| `nerd` | NERD | Straight-A overachiever, read the docs twice | homework speedruns, mech keyboards, correcting you | tech ▮▮▮▮▯ |
| `cat` | CAT | A cat. Tolerates you. | screaming, knocking mugs off desks, naps | ignorance ▮▮▮▮▮ |
| `dog` | DOG | A dachshund. Unconditional support, zero code review | fetch, sunbeam naps, eating homework | loyalty ▎▎▎▎▎ |
| `desi` | DESI GIRL | Main-character energy in a red kurta | chai, auntie network intel, bollywood plot twists | drama ▎▎▎▎▎ |

Each character has its own reply voice (normal pool, rushed reply, panic reply) — see `pickReply()` and the `PANIC` map in the prototype logic.

## 3. Animation set (per character, 6 frames each unless noted)

| Id | Loop | Trigger |
|---|---|---|
| `idle` | blink every ~2.4s | default |
| `land` | plays once | app open, New chat, character switch (parachute drop) |
| `think` | thought dots → lightbulb flicks on | normal reply being composed/streamed |
| `work` | typing at laptop, coffee steam, sweat | curse/rush words in prompt, or very fast typing |
| `irr` | fist-shaking, anger marks, decays to idle | 2+ clicks on companion within 1.3s |
| `scared` | trembling, wide eyes, "!!", sweat | a weapon is armed |
| `freak` | violent panic-typing: impact stars (frames 1–2), flying papers, keyboard smoke, speed lines | struck with an armed weapon |
| `sleep` | Zs + book on head | idle past sleep delay (default 25s) |
| `held` | dangling by pinched clothes/fur, wincing, small pain ticks | while being dragged |
| `break` | suit/nerd: cigarette break · thot: compact-mirror touch-up · cat: fur grooming · dog: bone chewing · desi: chai break | random during idle, every ~14–34s, lasts ~4.8s |
| `hop` | bounces on a mechanical keycap — crouch → leap → cap presses down with clack sparks → rebound; loops while keys keep coming | every keystroke in the input while idle (not busy/armed); stops 900 ms after the last key |

## 4. Chat behavior (state machine)

Master tick runs every **150 ms** (one animation frame per tick).

- **Send (Enter or ↑):** user bubble appears → companion enters `think` (or `work` if rushed) → after 2.4s (0.8s rushed) the reply streams word-by-word (default 90–100 ms/word, tweakable) with a `▌` cursor → `idle` with "done ✓".
- **Rush detection:** regex on the prompt — curse words (fuck/shit/damn/crap/bitch/wtf/…) or hurry words (hurry, faster, fast, quick, asap, immediately, rush, "now!"). Rushed replies stream at 2.5×.
- **Typing → keycap hop:** every keystroke while the companion is idle (not busy, not armed) puts it on the mechanical keycap (`hop`); mid-air keystrokes retrigger the bounce, so sustained typing = continuous hopping. Stops 900 ms after the last key.
- **Fast typing:** ≥12 keystrokes within 900 ms **while a reply is streaming** upgrades it to `work` mode ("okay okay, rushing!").
- **Irritation:** double-click companion → `irr`, recovers 1.8s after last poke ("…forgiven").
- **Sleep:** idle past `sleepDelay` → `sleep` ("zzz…"); any key/click wakes.
- **Breaks:** random idle breaks as above; any interaction interrupts.
- **Idle chatter:** while idle, the companion mutters a random in-character one-liner every ~9–25 s (5 quips per character, `QUIPS` map).

## 5. Weapons

Hover the companion → three pixel buttons appear above it: **swap** (character console), **weapon** (weapon console), **info** (system info). All popups are retro game-console panels (Press Start 2P, 4px dark borders, hard drop shadows).

| Weapon | Auto-prompt posted to chat on strike | Panic delay | Reply speed | Flavor |
|---|---|---|---|---|
| THE WHIP | `WORK FASTER AND GIVE ME THE RESULT` | 300 ms | 3× | animated 6-frame physics lash: coils → extends → cracks with spark |
| THE BAT | `DO IT AGAIN. PROPERLY. RIGHT NOW.` | 800 ms (dazed) | 2× | CSS arc swing |
| THE SLIPPER | `FINISH IT THIS INSTANT. DO NOT MAKE ME COME BACK THERE.` | 150 ms | 4× | CSS arc swing, instant fear |
| THE GUN | none — 50/50 roll: **hit** posts "⚠ SESSION TERMINATED", clears the chat and replays landing (real app: kills the `claude` process); **miss** re-rolls the effort level | — | — | muzzle flash, BANG! |
| THE NERF | none — always re-rolls the effort level, posts "⚡ EFFORT LEVEL → X" | — | — | foam dart, POP! |

**Effort level:** shown live in the model chip ("Claude Sonnet · effort: high"). Multiplies reply streaming speed (low 0.6× · medium 1× · high 1.5× · MAXIMUM 2.4×). Default: high.

Rules:
- Arming a weapon → companion goes `scared` (per-weapon scare bubble), cursor becomes crosshair, an armed chip shows next to the avatar.
- Clicking the companion while armed = **strike**: WHACK! overlay, auto user prompt (all caps), `freak` animation, per-character panic reply.
- **Auto-disarm 5 s** after arming/strike (timer resets on strike) → "phew… it's gone", back to `idle`.
- **W key** (outside the textarea): quick-draw last weapon / cycle whip → bat → slipper → gun → nerf.

## 6. Drag & drop

Mouse-down on the companion and drag: after 6 px it enters `held` (dangling by clothes/fur, "ow ow ow"), follows the cursor horizontally along the input box (clamped). On release it docks to whichever half it was dropped on ("ow. RUDE.") and the message column's side padding flips so streamed text never hides under the avatar. Click-after-drag is suppressed (150 ms guard).

## 7. Visual system

- Window: `#FAF9F5` surface, sidebar `#F2F0E7`, borders `#E8E4D8`, text `#3D3929`, accent coral `#E8734A` (matches Suit Guy's tie), muted `#8A8371`. Greeting in Lora serif; UI in system sans; console popups in Press Start 2P.
- Companion block has a very subtle `backdrop-filter: blur(1.5px)` so chat text softens behind it.
- Speech bubbles: dark `#3D3929` pill centered above the head, auto-clears after ~2.2s.
- Info popup shows: model, message count, est. tokens (chars/4), uptime, companion, mood label, armed weapon, context-window bar (fake %, grows with transcript).

## 8. Sprite API (`sprites.js`)

- `drawFrame(ctx, who, id, i, cell)` — any animation frame. `who ∈ {suit, thot, nerd, cat, dog, desi}`, `id` from §3, `i ∈ 0..5`.
- `drawIdle(ctx, who, blink, cell)` / `drawHero(ctx, who)` (512×128 banner).
- `drawWeapon(ctx, kind, cell)` — 32×32-grid HD weapon art; `drawWhipLash(ctx, frame, cell)` — whip crack frames; `drawIcon(ctx, 'swap'|'weapon'|'info', cell)` — 16×16 UI icons.
- Body functions (`manBody`, `thotBody`, `nerdBody`, `catBody`) share one option API: `{ oy, ox, tilt, crouch, headDrop, eyes: open|closed|squint|up|scared, brows, arms: down|half|up|chin|none, legs: none|tucked, mouth: 'open', blush }` — so all choreography in `frame()` is character-agnostic.
- Palette `P` at the top of the file is the single source of color truth.

## 9. Tweakable props (host Tweaks panel)

`startAs` (suit/thot/nerd/cat — default nerd), `companionSide` (right/left — default right), `sleepDelay` (5–60 s, default 25), `typingSpeed` (30–200 ms/word, default 100).

## 10. Implementation notes for the coding team

- All state lives in one component; animations are canvas redraws on the 150 ms tick — no CSS sprite sheets needed.
- Timers to respect on unmount: tick interval, stream interval, whip-lash interval, disarm timeout, global `keydown` + drag listeners (all cleaned in `componentWillUnmount`).
- Replies are canned pools; swap `pickReply`/`stream()` for a real LLM call, keeping mode transitions (`think`/`work` while pending, `idle` on completion) intact.
- Known simplifications: token/context stats are estimates; recents list is static; mouse-only drag (no touch); single chat thread.

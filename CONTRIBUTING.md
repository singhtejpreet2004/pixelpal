# Contributing to PixelPal

PixelPal is a Tauri v2 macOS menu-bar app: an always-on-top pixel pet that mirrors
what Claude Code is doing in your terminal. It types into your terminal, taps your
keyboard, and asks for scary macOS permissions — so this repo is deliberately
conservative about what may change and unusually strict about explaining *why* a
change is safe.

Read this file before your first PR. Then read [`docs/README.md`](docs/README.md),
which maps the spec documents and tells you which one is authoritative for what.

---

## 1. Ground rules (non-negotiable)

These are not style preferences. Each one exists for a reason, and PRs that break
them get closed rather than reworked.

### 1.1 `ui/sprites.js` is frozen — never modify it

`ui/sprites.js` is the design team's deliverable, shipped unchanged. It is the
**generative source of every PNG in `design-assets/`**: the strips, the weapons and
the icons are all rendered from it, and the app icon is rendered from it too
(`scripts/gen-icon.mjs`). Editing it silently invalidates every exported asset and
every reference sheet at once.

All rendering must go through its exports:

| Export | Use |
|---|---|
| `drawFrame(ctx, who, id, i, cell)` | any animation frame — `who ∈ {suit, thot, nerd, cat, dog, desi}`, `i ∈ 0..5` |
| `drawIdle(ctx, who, blink, cell)` | idle pose with blink state |
| `drawHero(ctx, who)` | 512×128 banner |
| `drawWeapon(ctx, kind, cell)` | 32×32-grid weapon art |
| `drawWhipLash(ctx, frame, cell)` | whip-crack physics frames |
| `drawIcon(ctx, 'swap'\|'weapon'\|'info', cell)` | 16×16 UI icons |

If you need a pose that does not exist, the answer is a new choreography in the
*caller*, composed from existing frames — not a new sprite. The grid is 64×64 cells
drawn at `cell = 2` onto a 128×128 canvas with `image-rendering: pixelated`; feet
anchor at rows 54–57 so every character shares a baseline. Palette `P` at the top of
the file is the single source of colour truth — do not hardcode hex values elsewhere.

`docs/reference/sprites.js` is a **byte-identical copy**, kept so the reference HTML
pages in `docs/reference/` open standalone with no build step. If `ui/sprites.js`
ever legitimately changes, that copy must be re-synced in the same commit:

```bash
cp ui/sprites.js docs/reference/sprites.js
diff -q ui/sprites.js docs/reference/sprites.js   # must print nothing
```

### 1.2 Strings and timings are verbatim

Character voices, quips, panic lines, break behaviours, weapon auto-prompts
(`WORK FASTER AND GIVE ME THE RESULT`, `DO IT AGAIN. PROPERLY. RIGHT NOW.`,
`FINISH IT THIS INSTANT. DO NOT MAKE ME COME BACK THERE.`) and every timing
(150 ms tick, 2.4 s think, 900 ms hop tail, 1.8 s irritation decay, 5 s auto-disarm,
~4.8 s breaks, 25 s sleep delay) come **exactly** as written in
[`docs/HANDOVER.md`](docs/HANDOVER.md).

Do not paraphrase, sentence-case, re-punctuate, or "improve" them. The lowercase and
the punctuation are the joke. A PR that fixes the grammar of a quip is a PR that
breaks the product.

Companion-facing strings live in `ui/characters.js`. Rust does not keep a second
copy of any weapon prompt — the frontend passes the text to `strike`, and Rust only
decides whether it may type it. Keep it that way.

### 1.3 Vanilla JS + canvas in the WebView

No React. No Vue. No Svelte. No bundler, no build step, no frontend dependencies at
all. `ui/sprites.js` is a dependency-free ES module and the rest of `ui/` stays that
way, because the whole point of the Tauri choice was that the design runs verbatim
with zero porting risk. The only entry in `devDependencies` is the Tauri CLI.

### 1.4 Tauri v2 + Rust backend is fixed

Not Electron (≈200 MB vs ≈10 MB), not native Swift (the sprite library would have to
be reimplemented). Tauri 2 gives transparent, always-on-top, all-Spaces windows and
tray apps natively, and the Rust side gives a real MCP server and unix-socket
handling. This is not up for substitution in a PR.

Likewise fixed: the single event bus. Hooks, MCP and the tray all funnel into one
append-only JSON-lines stream over `/tmp/pixelpal.sock`, so ordering stays sane and
a running app is debuggable with `nc -U /tmp/pixelpal.sock`. Do not add a second
side-channel into the state machine.

### 1.5 Zero telemetry, lazy permissions

PixelPal phones home to nothing, ever. No analytics, no crash reporting, no
"anonymous usage stats", no network calls that are not the user's own Claude Code
session.

Permissions (Accessibility, Input Monitoring, Notifications, Screen-adjacent APIs)
are requested **lazily and in context** — during onboarding's permission quests or on
first use of the feature that needs them — never at launch. Every one is skippable
and re-runnable from Settings, and skipping greys the feature out instead of nagging.

### 1.6 Destructive things ship confirmed and toggleable

Prompt injection and `kill_session` end up doing real damage to real work. Both ship
with:

- a **settings toggle** (`injection_enabled`), and
- **informed consent** (`injection_confirmed`), asked before PixelPal ever types
  anything anywhere.

THE GUN confirms *every single time*, not once — "you already agreed" is not a good
reason to end someone's session. Any new capability in this class inherits the same
two gates. See `docs/ARCHITECTURE.md` § "Consent is separate from preference".

---

## 2. Dev environment

macOS only (the app is `LSUIElement` + `ActivationPolicy::Accessory`, and the
injector, key tap and notifications are all AppKit-side).

```bash
xcode-select --install                                            # compiler toolchain
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh    # Rust (1.77+)
brew install node pnpm                                            # Node + pnpm
pnpm install                                                      # once, in the repo root
```

Verified toolchain at time of writing: Rust 1.97, Node 26, pnpm 11. `rust-version`
in `src-tauri/Cargo.toml` is `1.77`.

### Commands

| Command | What it does |
|---|---|
| `pnpm dev` | `tauri dev` — builds and runs the overlay. Ctrl-C in the terminal to stop. |
| `pnpm build` | `tauri build` — produces the `.app` and `.dmg`. |
| `pnpm icon` | Regenerates the app icon from `ui/sprites.js`, then runs `tauri icon`. |
| `pnpm sounds` | Regenerates every `.wav` in `ui/sfx/` from `scripts/gen-sounds.mjs`. See [`sounds/GENERATE.md`](sounds/GENERATE.md). |
| `cargo build --manifest-path src-tauri/Cargo.toml` | Build the Rust app crate. |
| `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets` | Lint. Must be warning-free before you open a PR. |
| `cargo test --manifest-path src-tauri/Cargo.toml` | Run the Rust unit tests. |

The repo is a Cargo workspace (`Cargo.toml` at the root) with three members:
`src-tauri`, `cli/pixelpal-emit`, `cli/pixelpal-mcp`. Drop `--manifest-path` to build
or test all three; release profile settings (`lto`, `opt-level = "s"`, `strip`) live
at the workspace root because `pixelpal-emit` runs on *every* Claude Code hook and
must stay tiny and fast.

In `pnpm dev` the app has no dock icon, so the only in-app quit paths are the tray
menu and — in debug builds only — right-clicking the pet.

---

## 3. Project layout

| Path | What lives there | Authoritative spec |
|---|---|---|
| [`ui/`](ui/README.md) | `index.html`, `style.css`, `main.js` (overlay entry), `machine.js` (mode machine), `companion.js` (sprite runtime), `characters.js` (voices/quips), `bubble.js`, `sfx.js`, `console.*`, `onboarding.*`, `sprites.js` (**frozen**), `sfx/*.wav` | `docs/HANDOVER.md` |
| [`src-tauri/`](src-tauri/README.md) | `lib.rs` (commands + setup), `overlay.rs` (click-through hit-testing), `tray.rs`, `state.rs` (state.json), `bus.rs` (unix socket), `hooks.rs`, `mcp.rs`, `injector.rs`, `keytap.rs`, `notify.rs`, `onboarding.rs`, `console.rs`, `status.rs` | `docs/ARCHITECTURE.md` |
| `cli/pixelpal-emit/` | The hook shim: writes one JSON line to the socket and exits (<5 ms, fire-and-forget) | `docs/HANDOFF-CLAUDE-CODE.md` §3a |
| `cli/pixelpal-mcp/` | The stdio MCP binary + socket bridge | `docs/HANDOFF-CLAUDE-CODE.md` §3b |
| [`scripts/`](scripts/README.md) | `gen-icon.mjs`, `gen-sounds.mjs` — both zero-dependency Node | — |
| `sounds/` | [`GENERATE.md`](sounds/GENERATE.md) — every sfxr preset seed, documented | — |
| [`design-assets/`](design-assets/README.md) | PNG exports of every sprite strip, weapon and icon — **generated**, never hand-edited | `ui/sprites.js` |
| [`docs/`](docs/README.md) | The spec set — start at its README | itself |

Sound files have their own note in [`ui/sfx/README.md`](ui/sfx/README.md).

Where a folder carries its own `README.md`, that README wins for local detail; this
table and `docs/README.md` are the map.

---

## 4. Testing

### What `cargo test` actually covers

20 unit tests, concentrated exactly where a mistake would be expensive:

- **`injector.rs`** — AppleScript escaping (including the real weapon prompts
  round-tripping intact), that the keystroke script addresses its target by bundle
  ID, that a hostile bundle ID cannot break out of the script, that PixelPal never
  targets *itself*, that the Accessibility step is skipped rather than aimed at a
  guess, and that the process-tree walk finds `claude` even when it presents as a
  node process.
- **`hooks.rs`** — the merge into `~/.claude/settings.json` is idempotent and
  non-destructive.
- **`onboarding.rs`** — every quest pane the flow offers actually resolves, and an
  unknown pane is refused rather than interpolated.

These are pure functions and string builders. That is not an accident — the
testable core was deliberately factored out of the untestable shell.

### What cannot be tested, at all

A large fraction of this app is macOS asking a human a question:

- **Permission dialogs** — Accessibility, Input Monitoring, Notifications, Screen
  Recording. No test can click them.
- **AX keystroke injection** — needs a granted permission, a real frontmost terminal
  and a live `claude` session.
- **The global key tap** — needs Input Monitoring granted and real hardware events.
- **Overlay rendering** — transparency, always-on-top, all-Spaces behaviour,
  click-through hit-testing, drag, and position persistence across relaunch.
- **Notifications and Focus-mode awareness**, **tray behaviour**, **the ⌥⌘P global
  hotkey**, **tmux injection**, **`kill_session`**.

**Therefore: every PR that touches any of the above must include manual test steps,
written out, in the commit body.** Not "tested manually" — the actual sequence, so
the next person can rerun it:

```

> **Build the whole workspace, not just the app.** `--manifest-path
> src-tauri/Cargo.toml` compiles only the `pixelpal` package; the two `cli/`
> binaries (`pixelpal-emit`, `pixelpal-mcp`) are separate workspace members and
> are silently left stale. Use `cargo build --workspace` from the repo root when
> you touch either of them, or you will test yesterday's shim.

Manual test:
1. pnpm dev; grant Accessibility when prompted.
2. In a tmux pane, run `claude`. Confirm the pane is found (stderr logs the pane id).
3. Hover the pet, press W twice to arm THE BAT, click the pet.
4. Expect: WHACK overlay + freak animation, and `DO IT AGAIN. PROPERLY. RIGHT NOW.`
   submitted into the tmux pane.
5. Deny Accessibility and repeat step 3: expect the clipboard fallback + notification.
```

> **After changing `pixelpal-emit`, reinstall the hooks.** The hook command in
> `~/.claude/settings.json` is an absolute path to a *copy* at
> `~/.pixelpal/bin/pixelpal-emit`, installed once. Rebuilding the workspace does
> not touch that copy, so Claude Code keeps running the old shim and your change
> appears to do nothing. Use the tray: **Claude Code → Reinstall hooks**. The
> info console shows `HOOKS: STALE — REINSTALL` when the two differ.

This is why commit bodies in this repo are unusually detailed. `git log` is the
regression suite for everything CI cannot reach — treat it as documentation you are
appending to, not paperwork.

### Known environment gotcha: `screencapture` is blind to the overlay

**On macOS, `screencapture` cannot see PixelPal's always-on-top overlay window
unless the terminal running it has been restarted since Screen Recording permission
was granted.** It captures the desktop and ordinary windows perfectly and silently
omits the overlay — which looks *exactly* like "the pet isn't rendering".

Do not debug into that hole. A blank screenshot proves nothing. Verify the overlay
with evidence that does not need the screen:

- Rust probes — `is_visible()`, `outer_position()` on the overlay window.
- The frontend's `set_hit_rect` calls — a non-empty hit-rect proves the canvas
  painted opaque pixels, because the rect is derived from what was actually drawn.
- stderr / the WebView console — event delivery, mode transitions, notification
  dispatch all log there.

If a change is genuinely visual, quit and reopen the terminal first, then capture —
or ask a maintainer to confirm and attach the GIF.

---

## 5. Commits and branches

### Conventional Commits

```
<type>(<scope>): <subject>

Body: why this change, not what it does. Manual test steps if the change
touches anything untestable.
```

- Types: `feat`, `fix`, `perf`, `refactor`, `test`, `docs`, `chore`, `ci`.
- Subject: imperative mood, **≤72 characters**, no trailing period.
- One logical change per commit. The history should read like a professional team
  built it — because reviewers of a keyboard-typing app read the history first.
- The body explains **why**. If the change is non-obvious, it explains what you
  considered and rejected. Milestone commits use the exact subjects listed in
  [`docs/KICKOFF-PROMPT.md`](docs/KICKOFF-PROMPT.md) §2.

### Branches

```
main                     ← releasable; never commit straight to it on a shared clone
├── feature/<scope>-<short-description>
├── fix/<short-description>
├── chore/<short-description>
└── hotfix/<short-description>
```

Rebase your branch on `main` before opening the PR. Never force-push `main`. Delete
your branch after merge.

### Contribution flow

```mermaid
flowchart LR
  A["Fork or clone"] --> B["Branch: feature / fix / chore"]
  B --> C["Commit — why in the body"]
  C --> D["clippy + cargo test"]
  D --> E["Manual test on macOS"]
  E --> F["Open PR"]
  F --> G{Review}
  G -->|changes requested| C
  G -->|approved| H[Squash merge to main]
  H --> I[Delete branch]
```

---

## 6. Pull request checklist

Copy this into the PR description and fill it in.

- [ ] **What changed** — one paragraph, plain language.
- [ ] **Why** — the problem, and why this is the right shape of fix.
- [ ] **How to test** — exact manual steps, including which permissions must be
      granted and what to expect when they are *denied*.
- [ ] **Screenshots / GIFs** for anything visual (and see §4 on `screencapture`
      before concluding the overlay is broken).
- [ ] `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets` is clean.
- [ ] `cargo test --manifest-path src-tauri/Cargo.toml` passes.
- [ ] `ui/sprites.js` untouched — or, if genuinely changed,
      `docs/reference/sprites.js` re-synced and `design-assets/` regenerated in the
      same commit.
- [ ] Strings and timings still match `docs/HANDOVER.md` verbatim.
- [ ] No new frontend dependency; no telemetry; no permission requested at launch.
- [ ] Any new destructive capability has a settings toggle **and** a confirmation.
- [ ] A "why" worth keeping was added to `docs/ARCHITECTURE.md`.

---

## 7. Code style

### Rust

- **Doc comments explain the why, not the what.** The comments in this repo are
  load-bearing; they are the reason a reviewer can trust the app. Read
  [`src-tauri/src/injector.rs`](src-tauri/src/injector.rs) before writing any — it is
  the exemplar, and the module reviewers will open first, because it types on the
  user's keyboard. Note how its header states the cascade, the failure mode that
  motivated targeting an app by bundle ID, and an explicit list of what the module
  will *never* do.
- Prefer obvious over clever in anything security- or permission-adjacent.
  AppleScript `keystroke` over a page of CGEvent calls, precisely because it can be
  read.
- Degrade loudly. Never let a failed injection or a denied permission report itself
  as success.
- Errors are `Result<_, String>` with messages a user could act on.

**The repo is not `cargo fmt` clean, and that is a known open decision** (roughly 73
files-worth of diff as of writing, mostly hand-laid comment blocks that rustfmt
would reflow and damage). Until it is resolved:

- **Match the surrounding style.** Do not reformat files you are editing.
- Do not add a repo-wide `cargo fmt` to your PR. If you want to settle the question,
  open an issue and discuss it separately from a behaviour change — a reformat diff
  buries the change it is bundled with, and this is a codebase where reviewers must
  be able to see exactly what moved.

### JavaScript

- ES modules, no build step, no dependencies.
- The state machine owns *when*; the renderer owns *what*. Keep animation choice out
  of the drawing code and drawing out of the machine.
- Clean up timers and listeners — the tick interval, stream interval, whip-lash
  interval, disarm timeout, global `keydown` and drag listeners all leak otherwise.

---

## 8. Code of conduct

Short version, no separate file needed.

Be decent. Assume good faith. Critique code, not people. No harassment, no
demeaning or exclusionary comments, no unwelcome attention — in issues, PRs, or
anywhere the project is discussed. Maintainers may edit, lock, or remove
contributions and may ban anyone whose behaviour they judge inappropriate.

Report problems privately to the maintainers via a GitHub issue marked for
maintainer attention, or by direct contact if the issue involves a maintainer.

---

## 9. Licence

MIT. By contributing, you agree your contributions are licensed under it. Any art or
audio you add must be generated in-repo (see `sounds/GENERATE.md`, `scripts/`) or
carry a documented, compatible licence — no downloaded assets of uncertain origin.

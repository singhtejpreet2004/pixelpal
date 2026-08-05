# PixelPal docs — what to read, and when

Five documents and two folders. They are not interchangeable: each is authoritative
for a different question, and when two disagree the rule below says which wins.

## Quick answer

| Your question | Read |
|---|---|
| Why is it built this way? | [`HANDOFF-CLAUDE-CODE.md`](HANDOFF-CLAUDE-CODE.md) |
| What exactly should the pet do, and when? | [`HANDOVER.md`](HANDOVER.md) |
| What was the plan, in what order? | [`KICKOFF-PROMPT.md`](KICKOFF-PROMPT.md) |
| How was it actually built, and why *that* way? | [`ARCHITECTURE.md`](ARCHITECTURE.md) |
| What does the behaviour look like running? | [`demo/`](demo) |
| What colour / which frame / what does it look like? | [`reference/`](reference) |

**Precedence:** `ARCHITECTURE.md` describes the code as built and wins on
implementation detail. `HANDOVER.md` wins on behaviour, strings and timings.
`HANDOFF-CLAUDE-CODE.md` wins on intent — the whys it records must survive any
refactor. Where the shipped app deliberately diverges from the demos,
`ARCHITECTURE.md` records the divergence and its reason.

---

## The documents

### `HANDOFF-CLAUDE-CODE.md` — the build brief

The architecture, and the **why** behind every top-level decision: Tauri v2 rather
than Electron or Swift, the transparent click-through overlay, the single unix-socket
event bus, hooks rather than terminal log-parsing, MCP *and* hooks rather than either
alone, and the injection cascade (tmux → Accessibility → clipboard). Also the
hook→animation map (§3a), the MCP tool list (§3b), the strike semantics (§3c),
notifications (§4), sound (§5), menu bar (§6), onboarding (§7) and the easter-egg
list (§8).

Authoritative for: **intent**. Those whys are meant to survive into
`ARCHITECTURE.md`; do not strip one without replacing it with a better one.

### `HANDOVER.md` — the behaviour spec

Frame-level. The 150 ms master tick, the full mode machine (`idle`, `land`, `think`,
`work`, `irr`, `scared`, `freak`, `sleep`, `held`, `break`, `hop`) with triggers and
decay times, the six characters with their hobbies and STRONG SUIT bars, rush
detection, idle chatter, breaks, drag-and-dock, the five weapons with their exact
auto-prompts and panic delays, effort levels, the visual system, and the `sprites.js`
API surface.

Authoritative for: **behaviour, strings and timings** — verbatim. Character voices,
quips, panic lines and weapon prompts come from here exactly as written. See
[`../CONTRIBUTING.md`](../CONTRIBUTING.md) §1.2.

Note: this document was written for the browser prototype, so a few of its file paths
and its `startAs` list predate the shipped repo layout and the dog/desi characters.
Behaviour and strings are still canon; paths are not.

### `KICKOFF-PROMPT.md` — the milestone plan

The M1–M8 build order, each milestone's definition of done, the exact commit subject
each milestone should carry, and the working rules the build ran under (conventional
commits, verbatim strings, destructive things confirmed and toggleable, permissions
lazy). Also the one-time repo setup.

Authoritative for: **milestone commit subjects** and the definition of done. Its
numbering is the one the build actually followed — it differs from the shorter list
in `HANDOFF-CLAUDE-CODE.md` §9.

### `ARCHITECTURE.md` — the as-built record

The largest document, and the one to read before changing Rust. Organised by
milestone, it carries every `HANDOFF` why forward into what was actually implemented,
plus every ambiguity resolved during the build and every place reality pushed back:
why click-through is decided in Rust by polling the cursor, why drag is manual rather
than `startDragging()`, why `state.json` lives at the documented path, why the MCP
server is hand-rolled JSON-RPC, why the injector names its target app instead of
typing into "whatever is in front", why consent is separate from preference, why the
key tap is listen-only and opt-in, why the onboarding mock dialogs were removed, and
what changed after the whip met real use.

Authoritative for: **implementation**. Every non-obvious decision you make belongs
here, in the same voice.

---

## The folders

### `demo/` — the behavioural prototypes

Self-contained, dependency-free HTML you can open directly in a browser:

- `Claude Companion Chat.html` — the companion's full behaviour, live.
- `Pixel Pal Onboarding.html` — the hiring-process flow.

These are the behavioural source of truth: when the spec is ambiguous, match the
demo.

> **The chat window in the demo is a HARNESS, not the product.** The window, sidebar,
> message list and canned replies exist only so the companion's reactions can be
> demonstrated in a browser. **The shipped product is the floating avatar alone.**
> Do not port the chat UI. Anything chat-shaped you find here — the transcript, the
> model chip, the info popup's token estimates — is scaffolding.

Onboarding is the one place the shipped app knowingly diverges: the prototype's mock
macOS permission dialogs are gone in favour of the real ones. See `ARCHITECTURE.md`
§ "The mock permission dialogs are gone".

### `reference/` — design reference

- `Design Guide.dc.html` — colour book, font book, component specs, motion table,
  asset index.
- `Suit Guy Reference Sheet.dc.html` — frame-by-frame reference for all seven loops.
- `Claude Chat Prototype.dc.html`, `Onboarding Prototype.dc.html` — the original
  prototype sources.
- `character-refs/` — character reference imagery.
- `sprites.js` — a **byte-identical copy** of `ui/sprites.js`, kept only so these
  pages open standalone. If `ui/sprites.js` ever changes, re-sync this copy in the
  same commit.
- `support.js` — generated runtime for the `.dc.html` pages; not part of the app.

### `media/` — screenshots and GIFs

Capture material for the root README. See [`media/README.md`](media/README.md).
Before you conclude a capture failed, read the `screencapture` gotcha in
[`../CONTRIBUTING.md`](../CONTRIBUTING.md) §4 — the overlay is invisible to
`screencapture` until the terminal has been restarted since Screen Recording was
granted.

---

## Which doc governs which part of the code

```mermaid
flowchart TD
  HANDOFF["HANDOFF-CLAUDE-CODE.md<br/>intent and whys"]
  HANDOVER["HANDOVER.md<br/>behaviour, strings, timings"]
  KICKOFF["KICKOFF-PROMPT.md<br/>M1-M8 plan"]
  ARCH["ARCHITECTURE.md<br/>as-built record"]
  DEMO["demo/<br/>behavioural prototypes"]
  REF["reference/<br/>design reference"]

  RUST["src-tauri/src/"]
  CLI["cli/ — emit + mcp"]
  UI["ui/ — machine, companion, characters"]
  SPR["ui/sprites.js — frozen"]
  ASSETS["design-assets/ + ui/sfx/"]

  HANDOFF --> ARCH
  HANDOFF --> RUST
  HANDOFF --> CLI
  KICKOFF --> ARCH
  ARCH --> RUST
  ARCH --> CLI
  HANDOVER --> UI
  DEMO --> UI
  REF --> SPR
  SPR --> ASSETS
  HANDOVER -.strings verbatim.-> UI
```

---

## Elsewhere in the repo

- [`../CONTRIBUTING.md`](../CONTRIBUTING.md) — ground rules, dev setup, testing,
  commit and PR conventions.
- [`../sounds/GENERATE.md`](../sounds/GENERATE.md) — how every `.wav` in `ui/sfx/` is
  synthesised, preset seed by preset seed.
- [`../CLAUDE.md`](../CLAUDE.md) — the short orientation Claude Code itself reads.

## RELEASING.md

How a build is produced, signed and verified before it ships: why PixelPal is
three binaries and all of them must be inside the `.app`, why the sidecar
staging runs before `tauri build` rather than alongside it, how to create the
free self-signed certificate, and how to verify a bundle before sending it to
anyone.

Companion to [`SETUP.md`](../SETUP.md) at the repo root, which is the guide for
people *using* PixelPal rather than building it.

# `design-assets/` — generated PNG exports

Every PNG in this directory is **generated from [`ui/sprites.js`](../ui/sprites.js)**.
None of it is hand-drawn, and none of it may be hand-edited.

`sprites.js` is the generative source of all pixel art in the project, and it is
frozen by contract ("use verbatim, never modify"). These exports exist so the
art can be *looked at* — in the design reference pages, in docs, in a PR review —
without booting the app. They are documentation, not runtime assets: nothing in
`ui/` or `src-tauri/` loads a file from this directory. The app draws every
sprite live on a canvas.

If a PNG and `sprites.js` ever disagree, `sprites.js` is right and the PNG is
stale.

```mermaid
flowchart LR
    P["palette P"] --> S["ui/sprites.js<br/>FROZEN source of truth"]
    S --> A["overlay canvas<br/>drawFrame / drawIdle"]
    S --> B["scripts/gen-icon.mjs<br/>app + tray icons"]
    S --> C["design-assets/*.png<br/>reference exports"]
    S --> D["docs/reference/*.html<br/>design guide, sheets"]
```

<!-- GIF: docs/media/sprite-strip.gif — 600x200, ~4s. A 768x128 strip's six frames playing back in order at 150 ms. -->
> _[ GIF placeholder: one 6-frame strip playing at the 150 ms master tick ]_

---

## Layout

75 PNGs in three subfolders.

### `sprites/<character>/` — 12 files each, for all six of `suit`, `thot`, `nerd`, `cat`, `dog`, `desi`

| File | Contents |
|---|---|
| `idle-open-blink-256x128.png` | The idle pose, two frames: eyes open and eyes closed (`drawIdle(..., blink, 2)`). |
| `hero-512x128.png` | The 512×128 banner from `drawHero(ctx, who)` — the body on a soft radial glow. |
| `land-strip-768x128.png` | 6 frames × 128 px. Parachute drop. |
| `think-strip-768x128.png` | 6 frames. Thought dots → lightbulb. |
| `work-strip-768x128.png` | 6 frames. Laptop typing. |
| `irr-strip-768x128.png` | 6 frames. Irritation. |
| `scared-strip-768x128.png` | 6 frames. A weapon is armed. |
| `freak-strip-768x128.png` | 6 frames. Struck. |
| `sleep-strip-768x128.png` | 6 frames. Zs and a book. |
| `held-strip-768x128.png` | 6 frames. Dangling mid-drag. |
| `break-strip-768x128.png` | 6 frames. Cigarette / touch-up / grooming / bone / chai. |
| `hop-strip-768x128.png` | 6 frames. Bouncing on a mechanical keycap. |

Each strip is one `drawFrame(ctx, who, id, i, 2)` call per 128 px cell, `i ∈ 0..5`
— the ten animation ids `frame()` implements. Feet anchor at grid rows 54–57 in
every frame, which is why the strips line up across characters.

### `weapons/`

| File | Contents |
|---|---|
| `weapons-all-640x128.png` | All five weapons from `drawWeapon` — whip, bat, slipper, gun, nerf — on the 32×32 grid. |
| `whiplash-strip-768x128.png` | The 6 whip-crack physics frames from `drawWhipLash`. |

### `icons/`

| File | Contents |
|---|---|
| `icons-swap-weapon-info-384x128.png` | The three 16×16 hover-button icons from `drawIcon`: `swap`, `weapon`, `info`. |

---

## Regenerating

**These PNGs arrived with the design handover as exports of `sprites.js`; the
repo does not currently commit an exporter that reproduces them.** That is a
gap, not a policy — if you need to re-export, write the exporter rather than
opening an image editor. `scripts/gen-icon.mjs` is the working model: it renders
`sprites.js` through a ~20-line canvas shim (`fillStyle` + `fillRect` are the
only two operations the library uses) and a hand-rolled PNG encoder built on
Node's `zlib`, with zero dependencies.

What *is* wired up today:

```bash
pnpm icon                          # app icon (1024x1024) -> src-tauri/icons/, then tauri icon
node scripts/gen-icon.mjs --tray   # per-character menu-bar faces -> src-tauri/icons/tray/
node scripts/gen-icon.mjs <who>    # app icon source for a specific character (default: suit)
```

Both write into `src-tauri/icons/`, not into this directory — but they render
from the same `sprites.js`, which is the point: the icon cannot drift from the
character art.

See [`scripts/`](../scripts/) and [`ui/README.md`](../ui/README.md) for the
sprite API and the frozen-library rules.

---

## Colour

`P`, the palette object at the top of `sprites.js`, is the **single source of
colour truth** for every pixel in this directory. Sampling a hex value out of a
PNG and pasting it into CSS is how drift starts; read it from `P` instead. The
Design Guide (`docs/reference/Design Guide.dc.html`) documents the colour book,
component specs and motion table built on top of it.

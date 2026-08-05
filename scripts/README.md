# `scripts/` — asset generators

Two Node scripts, both **zero-dependency** and both **generators**.

> Everything these scripts write is an **output**. The PNGs in
> `src-tauri/icons/` and the `.wav` files in `ui/sfx/` are committed for
> convenience, not because they are sources. Never hand-edit them — edit the
> generator (or `ui/sprites.js`) and re-run. A hand-tweaked asset is silently
> reverted the next time anyone regenerates.

They need nothing but a Node that can run ESM (`node:zlib`, `node:fs`,
`node:path`, `node:url` only). No `pnpm install` required for the scripts
themselves; `pnpm` is only involved because the shortcuts live in
`package.json`.

---

## `gen-icon.mjs` — app icon and menu-bar faces

Renders PixelPal's icons directly from `ui/sprites.js` — the same source of truth
the running app renders from — so the icon can never drift from the character
art.

It works because `sprites.js` only ever touches `ctx.fillStyle` and
`ctx.fillRect`. That makes a ~20-line `RgbaCanvas` shim plus a hand-rolled PNG
encoder (CRC32 + `deflateSync` + IHDR/IDAT/IEND) enough to run the real sprite
code outside a browser. `sprites.js` is dependency-free by contract, and this
script is what keeps that contract cheap to honour.

### Two modes

**App icon** (default):

```sh
pnpm icon                          # node scripts/gen-icon.mjs && tauri icon src-tauri/icons/source-1024.png
node scripts/gen-icon.mjs          # source PNG only, character defaults to "suit"
node scripts/gen-icon.mjs nerd     # any of suit | thot | nerd | cat | dog | desi
```

Writes **`src-tauri/icons/source-1024.png`** — a 1024×1024 idle pose, drawn on
the 64-cell sprite grid at `cell = 14` (64 × 14 = 896) and centred, leaving a
64 px margin all round. `pnpm icon` then hands that file to `tauri icon`, which
regenerates the rest of `src-tauri/icons/` (`32x32.png`, `64x64.png`,
`128x128.png`, `128x128@2x.png`, `icon.png`, `icon.icns`).

**Menu-bar faces**:

```sh
node scripts/gen-icon.mjs --tray
```

Writes **`src-tauri/icons/tray/{suit,thot,nerd,cat,dog,desi}.png`** — one 44×44
face per character, cropped from a 22×22-cell window around the head rendered at
`cell = 2`. 22 × 2 = 44 physical pixels is exactly what macOS wants for a 22 pt
menu-bar icon, so the face is authored pixels at 1:1 and never resampled.

`tray.rs` embeds these with `include_bytes!`, so **the tray icons are compiled
into the binary** — after regenerating them you must rebuild the Rust side for
the change to appear.

Note that `pnpm icon` does **not** run `--tray`. Regenerating the tray faces is a
separate, explicit command.

### When to re-run

- Any change to `ui/sprites.js` that alters a character's idle pose or palette.
- Changing which character is the app icon.
- Adding a character (also add it to `CHARACTERS` and `HEAD_TOP` in this script,
  and to `TRAY_FACES`/`CHARACTERS` in `src-tauri/src/tray.rs`).

`HEAD_TOP` in the script mirrors the unexported `HEADTOP` map inside
`sprites.js`. Duplicating it is safe only because the sprite library is frozen by
contract ("use verbatim, never modify"); if that ever changes, this map has to be
re-synced or the tray crops will slice through the wrong rows.

---

## `gen-sounds.mjs` — the retro SFX

Synthesises every sound effect the companion plays. PixelPal ships no downloaded
audio: the synthesiser is a dependency-free reimplementation of the **sfxr /
jsfxr** algorithm (DrPetter's sfxr, public domain), so there are no assets to
license and no binary blobs of unknown provenance in the repo.

```sh
pnpm sounds                        # == node scripts/gen-sounds.mjs
```

Writes one 16-bit mono PCM WAV at 44.1 kHz per preset into **`ui/sfx/`**:

`land-thud`, `bulb-ding`, `keyboard-clatter`, `whip-crack`, `bat-bonk`,
`slipper-slap`, `snore`, `quip-blip`, `confetti-fanfare`, `zzz`.

The script prints each file's duration and size as it goes. It overwrites
unconditionally and creates `ui/sfx/` if missing.

### Why the committed .wav files can be trusted

sfxr uses the platform RNG for its noise waveform, which would make every run
produce a slightly different file. This implementation seeds a deterministic
PRNG (mulberry32) per preset instead, so **the same parameters plus the same
`seed` always produce a byte-identical .wav**. That is what makes committing the
audio reasonable: anyone can re-run the script and diff the result against what
is in the repo. If a regenerated file differs, either the preset changed or
something is wrong.

### When to re-run

- Editing the `PRESETS` table (adding a sound, or retuning one — change a number,
  re-run, listen).
- Adding a new one-shot the frontend needs.

The `PRESETS` table in this script is the authoritative recipe.
[`sounds/GENERATE.md`](../sounds/GENERATE.md) is the human-readable half —
what each sound is for and how it is used. **Keep the two in sync**; a new preset
without a matching entry there is a sound nobody can find.

---

## Not generated here

`design-assets/` (the PNG exports of every sprite strip, weapon and icon) is not
produced by anything in this directory. See `design-assets/README.md`.

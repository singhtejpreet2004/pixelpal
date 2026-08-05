# `scripts/` — asset generators

Three Node scripts, all **zero-dependency** and all **generators**.

> Everything these scripts write is an **output**. The PNGs in
> `src-tauri/icons/` and the `.wav` files in `ui/sfx/` are committed for
> convenience, not because they are sources. Never hand-edit them — edit the
> generator (or `ui/sprites.js`) and re-run. A hand-tweaked asset is silently
> reverted the next time anyone regenerates.
>
> **The one exception is the app icon.** `src-tauri/icons/source-nerd-1024.png`
> is a hand-authored artwork file and a genuine *source*. It is not rendered
> from anything and nothing regenerates it. See below.

They need nothing but a Node that can run ESM (`node:zlib`, `node:fs`,
`node:path`, `node:url` only) — except `gen-app-icon.mjs`, which shells out to
the `tauri` CLI from `node_modules/.bin` and therefore needs `pnpm install`
first.

---

## `gen-app-icon.mjs` — the app icon

```sh
pnpm icon                          # == node scripts/gen-app-icon.mjs
```

Regenerates the macOS icon set from **`src-tauri/icons/source-nerd-1024.png`**,
a committed 1024×1024 RGBA artwork of the nerd character on a cream rounded
square, with the background already baked in. The script hands that file to
`tauri icon`, which writes `32x32.png`, `64x64.png`, `128x128.png`,
`128x128@2x.png`, `icon.png` and `icon.icns` into `src-tauri/icons/`.

`icon.icns` is what `bundle.icon` in `tauri.conf.json` points at, and it is
compiled into `PixelPal.app/Contents/Resources` at build time. **The icon
therefore travels inside the `.app`** — the source lives in the repo, so a
`.dmg` built on one machine shows the same icon on everybody else's.

Two behaviours worth knowing:

- **It validates before it generates.** A missing source, a non-1024×1024
  source or a non-RGBA source aborts the run rather than half-writing the set.
- **It prunes non-macOS output.** `tauri icon` always emits Windows
  (`Square*Logo.png`, `StoreLogo.png`, `icon.ico`), iOS and Android assets and
  offers no platform filter, so the script deletes them on every run. PixelPal
  is macOS-only and the repo stays that way.

### Why the app icon is not rendered from `sprites.js`

It used to be: `gen-icon.mjs` drew a 1024×1024 idle pose into
`source-1024.png`. That was replaced in **0.2.0** by the artwork file, because a
sprite-rendered pose is a bare character on transparency — it has no background
and reads badly at Finder and Dock sizes.

The sprite-rendered code path was **removed, not disabled**. `gen-icon.mjs` can
no longer write an app icon source at all, and `source-1024.png` is deleted. If
either comes back, `src-tauri/tests/icon_bundle.rs` fails — that suite pins the
icon source by CRC-32 and length, asserts every `bundle.icon` path exists with
the format and pixel size its name claims, and asserts the `.icns` carries the
full `ic07`/`ic08`/`ic09`/`ic10` retina set so macOS never upscales a small
entry.

To change the app icon: replace `source-nerd-1024.png`, run `pnpm icon`, then
update `ICON_SOURCE_CRC32` and `ICON_SOURCE_LEN` in that test. The test failure
is the point — swapping the app icon should be a deliberate, reviewable edit.

---

## `gen-icon.mjs` — menu-bar faces

Renders PixelPal's tray faces directly from `ui/sprites.js` — the same source of
truth the running app renders from — so the tray faces can never drift from the
character art. It does **not** touch the app icon.

It works because `sprites.js` only ever touches `ctx.fillStyle` and
`ctx.fillRect`. That makes a ~20-line `RgbaCanvas` shim plus a hand-rolled PNG
encoder (CRC32 + `deflateSync` + IHDR/IDAT/IEND) enough to run the real sprite
code outside a browser. `sprites.js` is dependency-free by contract, and this
script is what keeps that contract cheap to honour.

```sh
pnpm icon:tray                     # == node scripts/gen-icon.mjs --tray
```

Writes **`src-tauri/icons/tray/{suit,thot,nerd,cat,dog,desi}.png`** — one 44×44
face per character, cropped from a 22×22-cell window around the head rendered at
`cell = 2`. 22 × 2 = 44 physical pixels is exactly what macOS wants for a 22 pt
menu-bar icon, so the face is authored pixels at 1:1 and never resampled.

`tray.rs` embeds these with `include_bytes!`, so **the tray icons are compiled
into the binary** — after regenerating them you must rebuild the Rust side for
the change to appear.

`pnpm icon` and `pnpm icon:tray` are separate commands on purpose: the app icon
and the tray faces now come from different sources and have no reason to be
regenerated together.

### When to re-run

- Any change to `ui/sprites.js` that alters a character's idle pose or palette.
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

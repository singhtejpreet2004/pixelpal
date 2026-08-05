# Sounds — how every .wav in `ui/sfx/` is made

PixelPal ships no downloaded audio. Every sound is synthesised in-repo by
[`scripts/gen-sounds.mjs`](../scripts/gen-sounds.mjs), which is a dependency-free
reimplementation of the **sfxr / jsfxr** generator (DrPetter's sfxr, public
domain). Regenerate the whole set with:

```bash
pnpm sounds        # == node scripts/gen-sounds.mjs
```

*Why generate rather than download:* it keeps the licensing trivially clean for
an open-source project, keeps the repo small, and makes every sound editable by
anyone — change a number, re-run, listen.

## Reproducibility

sfxr uses the platform RNG for its noise waveform, which would make each run
produce a slightly different file. This generator seeds a deterministic PRNG
(mulberry32) per preset instead, so **the same parameters and the same `seed`
always produce a byte-identical .wav**. That is what makes it reasonable to
commit the audio: anyone can re-run the script and diff the result against what
is in the repo.

Format: 16-bit mono PCM, 44.1 kHz. All ten files together are under 250 KB.

## The presets

Parameters live in the `PRESETS` table in `scripts/gen-sounds.mjs` — that table
is the authoritative recipe. This is the human-readable half: what each sound is
and where the companion plays it.

| File | Seed | Character of the sound | Played when |
|---|---|---|---|
| `land-thud.wav` | `0x1a5d` | Low filtered noise thump with a fast pitch drop | The pet parachutes in — app launch, `SessionStart`, character switch |
| `bulb-ding.wav` | `0x2c11` | Two-note sine chime (arpeggio up) | `attention` / MCP `notify` — Claude needs you |
| `keyboard-clatter.wav` | `0x3f07` | One short, bright keycap clack | Retriggered every 95–225 ms while the pet is in `work` or `freak` |
| `whip-crack.wav` | `0x4b2e` | Rising noise hiss that snaps off | THE WHIP lands |
| `bat-bonk.wav` | `0x5d80` | Dull low square bonk | THE BAT lands |
| `slipper-slap.wav` | `0x6e33` | Flat, immediate noise slap | THE SLIPPER lands |
| `snore.wav` | `0x7a91` | Slow wobbling saw, heavily filtered | Every 5–8 s while the pet is asleep |
| `quip-blip.wav` | `0x8c40` | Tiny rising square blip | Under each idle mutter |
| `confetti-fanfare.wav` | `0x9e6b` | Rising arpeggio, repeated | Task done — the victory dance |
| `zzz.wav` | `0xa2f8` | Soft vibrato sine sigh | The moment the pet falls asleep |

## Why the clatter is not a loop

HANDOFF §5 calls for a "keyboard clatter loop". It ships as a single ~17 ms
clack that [`ui/sfx.js`](../ui/sfx.js) retriggers on a jittered interval with a
per-hit volume wobble. A looped buffer seams audibly and ticks like a metronome;
retriggering sounds like someone actually typing, and costs one small file
instead of a long one.

## Master mute

All playback goes through `ui/sfx.js`, which honours `sound_muted` from
`state.json` — the **Mute sound** item in the tray. Muting also stops the
clatter and the snoring immediately, not just the next one-shot.

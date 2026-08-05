# `ui/sfx/` — generated audio

The ten `.wav` files here are **build output, not source**. They are synthesised
in-repo by [`scripts/gen-sounds.mjs`](../../scripts/gen-sounds.mjs) from seeded
presets, so no third-party audio enters the project.

**Never hand-edit them.** Edit the preset in the script and regenerate:

```bash
pnpm sounds
```

Seeds, per-sound presets, sound character and the playback triggers are
documented in **[`sounds/GENERATE.md`](../../sounds/GENERATE.md)** — the
authoritative reference. `ui/sfx.js` is the playback side.

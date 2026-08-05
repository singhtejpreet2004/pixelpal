# docs/media — screenshots and GIFs

Every image referenced from a README lives here. The docs ship with placeholders
rather than broken image links, so an empty folder is the expected state until
someone records the captures.

## Finding what still needs recording

Placeholders are HTML comments, so they are invisible when rendered but greppable:

```bash
grep -rn "GIF: docs/media" --include="*.md" .
```

Each one names its intended filename, rough dimensions, duration, and what the
clip should show. Record it, drop it in this folder under that exact name, then
replace the placeholder block with the image:

```markdown
![The parachute drop](docs/media/parachute-drop.gif)
```

## Recording notes

- **Grant Screen Recording first, then restart your terminal.** macOS only
  applies the permission to processes started *after* it was granted. Until the
  restart, screen capture silently omits the always-on-top overlay window — the
  desktop and ordinary windows record fine, the pet does not appear, and the
  result looks exactly like a rendering bug. A blank capture proves nothing.
- Capture at 2x on a Retina display, then scale down. The sprites are pixel art
  at `image-rendering: pixelated`; downscaling from 2x keeps the edges crisp,
  while upscaling from 1x turns them to mush.
- Keep clips short and loopable. Most of these illustrate one beat — a landing,
  a strike, a mood change — and a 3–6 second loop reads better than a tour.
- Put the pet against an ordinary desktop, not a blank one. Half the point is
  that it lives on top of real work.
- Aim for under ~2 MB per GIF so the README stays quick to load on GitHub.
- No personal information in frame: check terminal scrollback, filenames, menu
  bar, and notification banners before recording.

## Suggested tooling

Anything that exports GIF will do. `Cmd-Shift-5` records natively to `.mov`;
convert with ffmpeg:

```bash
ffmpeg -i capture.mov -vf "fps=15,scale=800:-1:flags=lanczos,split[a][b];[a]palettegen[p];[b][p]paletteuse" \
  docs/media/parachute-drop.gif
```

The `palettegen`/`paletteuse` pass matters here: the default GIF palette
dithers flat pixel-art colours into noise.

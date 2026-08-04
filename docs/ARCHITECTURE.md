# PixelPal — Architecture

The build brief (`HANDOFF-CLAUDE-CODE.md`) carries the *why* behind every
top-level decision. This file carries those whys forward as they are actually
implemented, plus every ambiguity resolved during the build.

## M1 — overlay window + sprite runtime

### The overlay is one transparent window, larger than the pet

240×220 logical px, with the 128×128 sprite anchored bottom-centre. The extra
92 px of headroom is deliberate: speech bubbles (M2) and hover buttons (M5) draw
above the head, and growing the window later would move the pet under the user.

### Click-through is decided in Rust, by polling the cursor

`set_ignore_cursor_events(true)` stops the WebView receiving mouse events *at
all*, so a WebView-side hit-test can never notice the cursor coming back — it
would latch off permanently. Instead:

1. the frontend recomputes the sprite's **opaque bounding box** from canvas alpha
   after every 150 ms paint and reports it via `set_hit_rect`;
2. a ~30 Hz Rust loop compares the global cursor position against that box and
   toggles `set_ignore_cursor_events` only when the answer changes.

The hit-rect is the sprite's silhouette, not the window rectangle, so the pet
never eats a click meant for real work. Every window/AppKit call is marshalled
onto the main thread via `run_on_main_thread` — those APIs are main-thread-only.

A `drag_lock` flag forces the window interactive for the duration of a drag, so
a fast pointer cannot outrun the window and drop the gesture.

### Drag is manual, not `startDragging()`

`startDragging()` hands the gesture to the OS, which means no 6 px threshold, no
`held` animation (M2), and no drop callback. Instead the frontend uses pointer
capture and computes the new window origin as `screenX - clientX`: with
`decorations: false` the viewport origin *is* the window origin, so no round-trip
to Rust is needed to learn where the window currently is.

Position is written to disk once, on drop — not on every pointer sample.

### state.json lives at the documented path, not Tauri's app-data dir

`~/Library/Application Support/PixelPal/state.json` is fixed by HANDOFF §6.
Tauri's `app_data_dir()` derives from the bundle identifier and would produce
`.../dev.pixelpal.app/`, making the documented path wrong. So the path is built
from `$HOME`. Writes go through a temp file + rename so a crash cannot leave a
truncated state file, and an unreadable state file falls back to defaults rather
than blocking boot — the pet must always come up.

A saved position that no longer lands on any connected monitor (external display
unplugged) is discarded in favour of the default corner, rather than stranding
the pet off-screen.

### The sprite renders at 128 px, not the demo's 112 px

The Design Guide requires `image-rendering: pixelated` at **integer multiples**
only. The chat demo's 112 px was a concession to its input-box layout; the
standalone overlay has no such constraint, so the 128 px canvas is displayed 1:1
and every authored pixel is exactly one screen pixel.

### The app icon is generated from sprites.js

`scripts/gen-icon.mjs` renders Suit Guy's idle pose through a ~20-line canvas
shim and a hand-rolled PNG encoder (Node's `zlib` only). No image dependency
enters the project, and the icon cannot drift from the character art.

### Dev-only right-click quit

The app is dock-less from M1 (`LSUIElement` + `ActivationPolicy::Accessory`), but
the tray menu does not exist until M2 — leaving debug builds with no way to quit
from inside the app. `is_debug` gates a right-click-to-quit affordance that
disappears in release builds. The WebView's own context menu is suppressed
either way; it has no place on a desktop pet.

### Capabilities stay minimal

All window mutation goes through PixelPal's own commands rather than the JS
window API, so the capability file needs `core:default` and nothing else. The
frontend uses `withGlobalTauri` instead of `@tauri-apps/api` imports, which keeps
the WebView bundler-free — `sprites.js` is dependency-free and stays that way.

// The daily cat cameo (HANDOFF §8): "once/day the cat walks across the bottom
// of the screen" — even when the cat is not the hired character. That is the
// joke, so this deliberately ignores whoever is currently employed.
//
// It gets its own window because the overlay is 240 px wide and the cat has a
// whole screen to cross. The window never accepts the cursor (Rust pins
// ignore_cursor_events on), so this is a strip of scenery, not a control.
//
// No new art: the walk is `land` frames 3-5, the same three post-touchdown
// frames the graduation walk borrows, for the same reason — sprites.js is
// frozen and choreography happens by choosing frames.

import { drawFrame } from './sprites.js';

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

/** Master tick, matching the companion's own cadence. */
const TICK_MS = 150;
/** Authored 64-cell grid at cell 2 -> the 128 px canvas. */
const CELL = 2;
/** Post-touchdown `land` frames, used as a walk cycle. */
const WALK_FRAMES = [3, 4, 5];
/** Logical pixels per tick. Unhurried — it is a cat, it is not in a rush. */
const STEP_PX = 11;
/** Start and finish fully off-screen, so it enters and leaves cleanly. */
const SPRITE_PX = 128;

const canvas = document.getElementById('cat');
const ctx = canvas.getContext('2d');

let timer = null;

function stop() {
  clearInterval(timer);
  timer = null;
  ctx.clearRect(0, 0, SPRITE_PX, SPRITE_PX);
  invoke('end_cat_walk').catch((err) => console.error('[pixelpal]', err));
}

/** Walks the cat from off the left edge to off the right edge, once. */
function walk(screenWidth) {
  if (timer) return; // already strolling
  let x = -SPRITE_PX;
  let frame = 0;

  timer = setInterval(() => {
    x += STEP_PX;
    if (x > screenWidth) {
      stop();
      return;
    }
    canvas.style.transform = `translateX(${x}px)`;
    ctx.clearRect(0, 0, SPRITE_PX, SPRITE_PX);
    drawFrame(ctx, 'cat', 'land', WALK_FRAMES[frame % WALK_FRAMES.length], CELL);
    frame += 1;
  }, TICK_MS);
}

listen('pixelpal://cameo', (event) => {
  const width = typeof event.payload === 'number' ? event.payload : window.innerWidth;
  walk(width);
}).catch((err) => console.error('[pixelpal]', err));

// The sprite runtime: owns the 150 ms master tick and paints one frame per tick
// onto the overlay canvas. Everything visual goes through sprites.js — this file
// only decides *which* frame to ask for.
//
// M1 drives idle/blink only; the mode machine from HANDOVER §3-4 lands in M2,
// which is why `setMode` already exists and `paint()` dispatches on mode.

import { drawFrame, drawIdle } from './sprites.js';

/** Master tick. One sprite frame per tick (~6.7 fps, chunky on purpose). */
export const TICK_MS = 150;

/** Authored cell size; 64x64 grid x 2 = the 128 px canvas. */
const CELL = 2;
const CANVAS_SIZE = 128;

/** Every loop is 6 frames. */
const LOOP_FRAMES = 6;
/** Idle is a static pose that blinks for one tick every 16th tick. */
const BLINK_PERIOD = 16;
/** `land` plays once over 7 ticks, then holds its last frame. */
const LAND_TICKS = 7;

export const CHARACTERS = ['suit', 'thot', 'nerd', 'cat', 'dog', 'desi'];
const FALLBACK_CHARACTER = 'nerd';

/**
 * The victory boogie.
 *
 * sprites.js has no celebration loop and is frozen, so this one is
 * choreographed rather than drawn: `irr` frames 0 and 2 are a clean lean-left /
 * lean-right with arms half-raised — the anger marks and the scowl dust live on
 * frames 1 and 3, which we simply never ask for. Adding a per-step bob on top
 * turns the sway into a dance.
 *
 * Nothing in the sprite library is modified: we only choose frames and
 * translate the canvas, which is exactly what the drawFrame API is for.
 *
 * `lift` is in grid cells, not pixels.
 */
const DANCE_STEPS = [
  { frame: 0, lift: 0 },
  { frame: 2, lift: 3 },
  { frame: 0, lift: 1 },
  { frame: 2, lift: 4 },
];

/**
 * The walk home at the end of onboarding (HANDOFF §7 step 6: "walks — land
 * frames 4-6 reused as steps — to the saved corner").
 *
 * Same discipline as the dance: sprites.js has no walk cycle and is frozen, so
 * this borrows the three post-touchdown frames of `land`, where the canopy is
 * gone and the legs are already moving under the body.
 */
const WALK_FRAMES = [3, 4, 5];

/**
 * The approving nod (HANDOFF §8: typing "please" earns "a single approving
 * nod"). Same discipline as the dance and the walk — no new art, just the idle
 * pose dipped and lifted on the canvas.
 *
 * `dip` is in grid cells.
 */
const NOD_STEPS = [{ dip: 0 }, { dip: 2 }, { dip: 3 }, { dip: 1 }, { dip: 0 }];

/**
 * Fainting at `rm -rf` (HANDOFF §8: "flat on back, one leg twitch").
 *
 * Rotating the sprite a quarter turn about its feet is the whole trick: the
 * character ends up flat on its back without a single new pixel. The twitch is
 * a one-cell wobble every other tick.
 */
const FAINT_TWITCH_CELLS = 1;

export class Companion {
  /**
   * @param {HTMLCanvasElement} canvas the 128x128 sprite canvas
   * @param {string} character one of CHARACTERS
   */
  constructor(canvas, character) {
    this.canvas = canvas;
    // willReadFrequently: the hit-rect is recomputed from alpha every tick, and
    // without this hint WebKit keeps the surface on the GPU and every read
    // stalls on a readback.
    this.ctx = canvas.getContext('2d', { willReadFrequently: true });
    this.who = CHARACTERS.includes(character) ? character : FALLBACK_CHARACTER;
    this.mode = 'idle';
    this.frame = 0;
  }

  setCharacter(who) {
    if (!CHARACTERS.includes(who) || who === this.who) return;
    this.who = who;
    this.paint();
  }

  /**
   * Switches animation and restarts its frame counter. Deliberately does *not*
   * paint: the state machine changes mode part-way through a tick and paints
   * once at the end, so a mode set mid-tick shows frame 0 — matching the
   * prototype's ordering exactly.
   */
  setMode(mode) {
    if (mode === this.mode) return;
    this.mode = mode;
    this.frame = 0;
  }

  /** Advances one master tick. Painting is the caller's business. */
  advance() {
    this.frame += 1;
  }

  paint() {
    const { ctx, who, frame } = this;
    ctx.clearRect(0, 0, CANVAS_SIZE, CANVAS_SIZE);
    if (this.mode === 'idle') {
      drawIdle(ctx, who, frame % BLINK_PERIOD === BLINK_PERIOD - 1, CELL);
    } else if (this.mode === 'land') {
      drawFrame(ctx, who, 'land', Math.min(LOOP_FRAMES - 1, frame), CELL);
    } else if (this.mode === 'nod') {
      const step = NOD_STEPS[Math.min(frame, NOD_STEPS.length - 1)];
      ctx.save();
      ctx.translate(0, step.dip * CELL);
      drawIdle(ctx, who, false, CELL);
      ctx.restore();
    } else if (this.mode === 'faint') {
      // Rotate about the feet (row ~56 of the 64-cell grid) so the body falls
      // backwards from where it was standing rather than spinning in place.
      const feet = 56 * CELL;
      ctx.save();
      ctx.translate(CANVAS_SIZE / 2, feet);
      ctx.rotate(-Math.PI / 2);
      ctx.translate(-CANVAS_SIZE / 2, -feet);
      // The leg twitch: every other tick, a single cell of wobble.
      if (frame % 2 === 1) ctx.translate(0, FAINT_TWITCH_CELLS * CELL);
      drawIdle(ctx, who, true, CELL);
      ctx.restore();
    } else if (this.mode === 'walk') {
      drawFrame(ctx, who, 'land', WALK_FRAMES[frame % WALK_FRAMES.length], CELL);
    } else if (this.mode === 'dance') {
      const step = DANCE_STEPS[frame % DANCE_STEPS.length];
      ctx.save();
      ctx.translate(0, -step.lift * CELL);
      drawFrame(ctx, who, 'irr', step.frame, CELL);
      ctx.restore();
    } else {
      drawFrame(ctx, who, this.mode, frame % LOOP_FRAMES, CELL);
    }
  }

  /** True once a one-shot animation (currently only `land`) has finished. */
  get animationDone() {
    return this.mode === 'land' && this.frame >= LAND_TICKS;
  }

  /**
   * The opaque bounding box of the current frame, in canvas pixels.
   * Used to decide where the overlay window accepts clicks — the sprite's own
   * silhouette, not the window rectangle.
   *
   * @returns {{x: number, y: number, width: number, height: number}}
   */
  opaqueBounds() {
    const { data } = this.ctx.getImageData(0, 0, CANVAS_SIZE, CANVAS_SIZE);
    let minX = CANVAS_SIZE;
    let minY = CANVAS_SIZE;
    let maxX = -1;
    let maxY = -1;

    for (let y = 0; y < CANVAS_SIZE; y += 1) {
      for (let x = 0; x < CANVAS_SIZE; x += 1) {
        if (data[(y * CANVAS_SIZE + x) * 4 + 3] === 0) continue;
        if (x < minX) minX = x;
        if (x > maxX) maxX = x;
        if (y < minY) minY = y;
        if (y > maxY) maxY = y;
      }
    }

    if (maxX < 0) return { x: 0, y: 0, width: 0, height: 0 };
    return { x: minX, y: minY, width: maxX - minX + 1, height: maxY - minY + 1 };
  }
}

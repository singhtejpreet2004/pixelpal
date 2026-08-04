// Overlay entry point: boots the sprite runtime, keeps the Rust side informed
// of the sprite's hit-rect, and implements drag-to-move.

import { Companion, TICK_MS } from './companion.js';

const { invoke } = window.__TAURI__.core;

/** Pointer travel before a click becomes a drag (matches the demo). */
const DRAG_THRESHOLD_PX = 6;
/** Don't re-send a hit-rect that moved by less than this. */
const HIT_RECT_EPSILON = 0.5;

const canvas = document.getElementById('companion');

/** @type {Companion} */
let companion;
/** Last hit-rect pushed to Rust, so we only send real changes. */
let lastHitRect = null;

/**
 * The sprite's opaque box in window coordinates (CSS px from the window's
 * top-left), which is what the Rust hit-test expects.
 */
function currentHitRect() {
  const bounds = companion.opaqueBounds();
  const rect = canvas.getBoundingClientRect();
  const scaleX = rect.width / canvas.width;
  const scaleY = rect.height / canvas.height;
  return {
    x: rect.left + bounds.x * scaleX,
    y: rect.top + bounds.y * scaleY,
    width: bounds.width * scaleX,
    height: bounds.height * scaleY,
  };
}

function changedEnough(a, b) {
  if (!a) return true;
  return (
    Math.abs(a.x - b.x) > HIT_RECT_EPSILON ||
    Math.abs(a.y - b.y) > HIT_RECT_EPSILON ||
    Math.abs(a.width - b.width) > HIT_RECT_EPSILON ||
    Math.abs(a.height - b.height) > HIT_RECT_EPSILON
  );
}

function reportHitRect() {
  const rect = currentHitRect();
  if (!changedEnough(lastHitRect, rect)) return;
  lastHitRect = rect;
  invoke('set_hit_rect', rect).catch(reportError);
}

// ---------- drag ----------

/** Pointer offset inside the window when the grab started. */
let grab = null;
let dragging = false;
let pendingMove = null;
let moveScheduled = false;
let lastWindowPos = null;

function flushMove() {
  moveScheduled = false;
  if (!pendingMove) return;
  const move = pendingMove;
  pendingMove = null;
  lastWindowPos = move;
  invoke('move_overlay', move).catch(reportError);
}

function queueMove(x, y) {
  pendingMove = { x, y };
  if (moveScheduled) return;
  moveScheduled = true;
  requestAnimationFrame(flushMove);
}

function onPointerDown(event) {
  if (event.button !== 0) return;
  canvas.setPointerCapture(event.pointerId);
  // clientX/Y is the offset inside the window; with decorations off the window
  // origin and the viewport origin are the same point, so screen - client is
  // the window's position and needs no round-trip to Rust.
  grab = { x: event.clientX, y: event.clientY, screenX: event.screenX, screenY: event.screenY };
  dragging = false;
  invoke('set_drag', { active: true }).catch(reportError);
  event.preventDefault();
}

function onPointerMove(event) {
  if (!grab) return;
  if (!dragging) {
    const travelled = Math.hypot(event.screenX - grab.screenX, event.screenY - grab.screenY);
    if (travelled < DRAG_THRESHOLD_PX) return;
    dragging = true;
    canvas.classList.add('dragging');
  }
  queueMove(event.screenX - grab.x, event.screenY - grab.y);
}

function onPointerUp(event) {
  if (!grab) return;
  if (canvas.hasPointerCapture(event.pointerId)) canvas.releasePointerCapture(event.pointerId);
  grab = null;
  invoke('set_drag', { active: false }).catch(reportError);
  if (!dragging) return;
  dragging = false;
  canvas.classList.remove('dragging');
  flushMove();
  if (lastWindowPos) invoke('save_position', lastWindowPos).catch(reportError);
}

function reportError(err) {
  console.error('[pixelpal]', err);
}

// ---------- boot ----------

async function boot() {
  const [state, debug] = await Promise.all([invoke('load_overlay_state'), invoke('is_debug')]);

  companion = new Companion(canvas, state.character);
  companion.paint();
  reportHitRect();

  setInterval(() => {
    companion.tick();
    reportHitRect();
  }, TICK_MS);

  canvas.addEventListener('pointerdown', onPointerDown);
  canvas.addEventListener('pointermove', onPointerMove);
  canvas.addEventListener('pointerup', onPointerUp);
  canvas.addEventListener('pointercancel', onPointerUp);

  // The WebView's own context menu has no place on a desktop pet. In dev it is
  // replaced by the only available quit (the tray menu arrives in M2).
  document.addEventListener('contextmenu', (event) => {
    event.preventDefault();
    if (debug) invoke('quit_app').catch(reportError);
  });
}

boot().catch(reportError);

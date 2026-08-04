// Overlay entry point: boots the sprite runtime and its mode machine, keeps the
// Rust side informed of the sprite's hit-rect, implements drag-to-move, and
// relays tray commands into the companion.

import { Companion, TICK_MS } from './companion.js';
import { Bubble } from './bubble.js';
import { CompanionMachine } from './machine.js';

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

/** Pointer travel before a click becomes a drag (matches the demo). */
const DRAG_THRESHOLD_PX = 6;
/** Don't re-send a hit-rect that moved by less than this. */
const HIT_RECT_EPSILON = 0.5;
/** A click landing this soon after a drag is part of the drag, not a poke. */
const CLICK_SUPPRESS_MS = 150;

const EVENT_CHARACTER = 'pixelpal://character';
const EVENT_ARM = 'pixelpal://arm';
const EVENT_MUTE = 'pixelpal://mute';
const EVENT_HOOK = 'pixelpal://hook';
const EVENT_MCP = 'pixelpal://mcp';

const canvas = document.getElementById('companion');
const bubbleElement = document.getElementById('bubble');

/** @type {Companion} */
let companion;
/** @type {CompanionMachine} */
let machine;
/** Last hit-rect pushed to Rust, so we only send real changes. */
let lastHitRect = null;
/** M6 owns playback; M2 only has to remember the setting. */
let soundMuted = false;
/** Last mood pushed to Rust, so get_companion_status can answer truthfully. */
let lastReported = null;

/** The mode machine lives here, but MCP asks Rust — so keep Rust informed. */
function reportMood() {
  const mood = companion.mode;
  const armed = machine.armed ?? null;
  if (lastReported && lastReported.mood === mood && lastReported.armed === armed) return;
  lastReported = { mood, armed };
  invoke('report_mood', { mood, armed }).catch(reportError);
}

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
let dragEndedAt = 0;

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
  machine.wake();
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
    machine.beginHold();
  }
  queueMove(event.screenX - grab.x, event.screenY - grab.y);
}

function onPointerUp(event) {
  if (!grab) return;
  if (canvas.hasPointerCapture(event.pointerId)) canvas.releasePointerCapture(event.pointerId);
  grab = null;
  invoke('set_drag', { active: false }).catch(reportError);
  if (!dragging) {
    // A poke on an armed companion is a strike; Claude can ask about both.
    const struck = machine.poke();
    invoke(struck ? 'note_strike' : 'note_poke').catch(reportError);
    return;
  }
  dragging = false;
  dragEndedAt = Date.now();
  canvas.classList.remove('dragging');
  machine.endHold();
  flushMove();
  if (lastWindowPos) invoke('save_position', lastWindowPos).catch(reportError);
}

function onClick() {
  // Pointer-up already handled the poke; this only guards the stray click that
  // WebKit synthesises at the end of a drag.
  if (Date.now() - dragEndedAt < CLICK_SUPPRESS_MS) return;
}

function reportError(err) {
  console.error('[pixelpal]', err);
}

// ---------- boot ----------

async function boot() {
  const state = await invoke('load_overlay_state');
  soundMuted = state.sound_muted ?? false;

  companion = new Companion(canvas, state.character);
  machine = new CompanionMachine({ companion, bubble: new Bubble(bubbleElement) });
  // Every launch is a parachute drop (HANDOVER §3: land plays once on app open).
  machine.setMode('land');
  companion.paint();
  reportHitRect();

  setInterval(() => {
    machine.tick();
    reportHitRect();
    reportMood();
  }, TICK_MS);

  canvas.addEventListener('pointerdown', onPointerDown);
  canvas.addEventListener('pointermove', onPointerMove);
  canvas.addEventListener('pointerup', onPointerUp);
  canvas.addEventListener('pointercancel', onPointerUp);
  canvas.addEventListener('click', onClick);

  await listen(EVENT_CHARACTER, (event) => machine.switchTo(event.payload));
  await listen(EVENT_ARM, (event) => machine.arm(event.payload));
  await listen(EVENT_MUTE, (event) => {
    soundMuted = event.payload;
  });
  await listen(EVENT_HOOK, (event) => machine.applyHookEvent(event.payload));
  await listen(EVENT_MCP, (event) => machine.applyMcpCall(event.payload));

  // The WebView's own context menu has no place on a desktop pet. Quitting
  // lives in the tray now, so right-clicking the pet does nothing at all.
  document.addEventListener('contextmenu', (event) => event.preventDefault());
}

boot().catch(reportError);

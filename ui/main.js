// Overlay entry point: boots the sprite runtime and its mode machine, keeps the
// Rust side informed of the sprite's hit-rect, implements drag-to-move, and
// relays tray commands into the companion.

import { Companion, TICK_MS } from './companion.js';
import { Bubble } from './bubble.js';
import { CompanionMachine } from './machine.js';
import { drawIcon, drawWeapon, drawWhipLash } from './sprites.js';
import { EFFORTS, WEAPONS, WEAPON_KEYS } from './characters.js';
import { Sfx } from './sfx.js';

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

/**
 * When a press becomes a drag rather than a click.
 *
 * Travel alone is not enough. At the demo's flat 6 px, ordinary trackpad drift
 * during a click reclassified the press as a drag — so `onPointerUp` took the
 * drag branch and the strike silently never happened. That was the "sometimes
 * clicking while armed does nothing" bug.
 *
 * So: a big movement is a drag immediately, and a small one only counts once
 * the pointer has been held long enough to mean it.
 */
const DRAG_THRESHOLD_PX = 6;
const DRAG_SLOP_PX = 16;
const DRAG_DWELL_MS = 160;
/** Don't re-send a hit-rect that moved by less than this. */
const HIT_RECT_EPSILON = 0.5;
/** A click landing this soon after a drag is part of the drag, not a poke. */
const CLICK_SUPPRESS_MS = 150;

const EVENT_CHARACTER = 'pixelpal://character';
const EVENT_ARM = 'pixelpal://arm';
const EVENT_MUTE = 'pixelpal://mute';
const EVENT_HOOK = 'pixelpal://hook';
const EVENT_MCP = 'pixelpal://mcp';
const EVENT_KEYSTROKE = 'pixelpal://keystroke';
const EVENT_QUICKDRAW = 'pixelpal://quickdraw';
const EVENT_ONBOARDING = 'pixelpal://onboarding';
const EVENT_KEYTAP = 'pixelpal://keytap';

const canvas = document.getElementById('companion');
const bubbleElement = document.getElementById('bubble');
const hotzone = document.getElementById('hotzone');
const toolsElement = document.getElementById('tools');
const armedChip = document.getElementById('armed');
const lashCanvas = document.getElementById('lash');
const whackElement = document.getElementById('whack');

/** Whip crack: 6 frames at 75 ms (Design Guide motion table). */
const LASH_FRAME_MS = 75;
const LASH_FRAMES = 6;
const WHACK_MS = 520;
/** Walk-home safety ceiling: onboarding.rs caps the stroll itself at 3 s. */
const WALK_HOLD_MS = 4000;
/**
 * Shaking the pet (HANDOFF §8: "grab and shake the pet violently → drops pixel
 * coins"). A shake is a run of direction reversals inside a short window —
 * counting reversals rather than speed is what separates a shake from someone
 * simply dragging the pet quickly across the screen.
 */
const SHAKE_REVERSALS = 5;
const SHAKE_WINDOW_MS = 700;
/** Don't drop a second handful the instant the first lands. */
const SHAKE_COOLDOWN_MS = 4000;
/** Effort levels the gun and the nerf re-roll between. */
let effort = 'high';
/** Quick-draw remembers what you last reached for. */
let lastWeapon = 'whip';

/** @type {Companion} */
let companion;
/** @type {CompanionMachine} */
let machine;
/** Last hit-rect pushed to Rust, so we only send real changes. */
let lastHitRect = null;
/** @type {Sfx} */
let sfx;
/** Last mood pushed to Rust, so get_companion_status can answer truthfully. */
let lastReported = null;
/** True while the cursor is over the sprite or its tool row. */
let hovering = false;
/**
 * Whether the system-wide key tap is running.
 *
 * When it is, this window's own W handler is redundant — the tap already
 * delivers W from everywhere, including from here. Running both for one press
 * arms a weapon and then cycles straight past it.
 */
let keytapRunning = false;

/**
 * Onboarding state (M7).
 *
 * `tutorial` is on for the whole hiring process. It makes two changes to how
 * the pet behaves, both so the lesson cannot have real consequences: a strike
 * is played out locally instead of typing into the user's live Claude Code
 * session (HANDOFF §7 step 5 asks for a sandbox echo), and the practice drag is
 * a rehearsal that is not written to state.json — the pet walks back to its
 * saved corner at graduation.
 */
let tutorial = false;
/** True between the parachute launching and the flow being told it landed. */
let awaitingLanding = false;

/** Reports a completed sparring exercise to the onboarding checklist. */
function noteTutorial(kind) {
  if (!tutorial) return;
  invoke('tutorial_event', { kind }).catch(reportError);
}

/** Paints the pixel icons into the hover buttons once, at boot. */
function paintTools() {
  for (const canvasEl of toolsElement.querySelectorAll('canvas')) {
    drawIcon(canvasEl.getContext('2d'), canvasEl.dataset.icon, 2);
  }
}

/** Shows or hides the armed-weapon chip and the crosshair cursor. */
function renderArmed(weapon) {
  canvas.classList.toggle('armed', Boolean(weapon));
  armedChip.classList.toggle('visible', Boolean(weapon));
  if (!weapon) return;
  noteTutorial('weapon');
  // Remember where a strike should type while the user is still looking at it.
  // Doing this at arm time rather than at impact is the whole fix: the click
  // that lands the strike can pull focus to PixelPal (see injector.rs).
  invoke('capture_injection_target').catch(reportError);
  const ctx = armedChip.getContext('2d');
  ctx.clearRect(0, 0, armedChip.width, armedChip.height);
  drawWeapon(ctx, weapon, 2);
}

function setHovering(next) {
  if (hovering === next) return;
  hovering = next;
  hotzone.classList.toggle('hovered', next);
}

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
  const sprite = {
    left: rect.left + bounds.x * scaleX,
    top: rect.top + bounds.y * scaleY,
    right: rect.left + (bounds.x + bounds.width) * scaleX,
    bottom: rect.top + (bounds.y + bounds.height) * scaleY,
  };

  // While the tools are up they must be clickable, so the interactive region
  // grows to cover them. Shrinking back is what lets the cursor leave.
  const boxes = [sprite];
  if (hovering) {
    const tools = toolsElement.getBoundingClientRect();
    boxes.push({ left: tools.left, top: tools.top, right: tools.right, bottom: tools.bottom });
  }
  if (machine?.armed) {
    const chip = armedChip.getBoundingClientRect();
    boxes.push({ left: chip.left, top: chip.top, right: chip.right, bottom: chip.bottom });
  }

  const left = Math.min(...boxes.map((b) => b.left));
  const top = Math.min(...boxes.map((b) => b.top));
  const right = Math.max(...boxes.map((b) => b.right));
  const bottom = Math.max(...boxes.map((b) => b.bottom));
  return { x: left, y: top, width: right - left, height: bottom - top };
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
/** Direction-reversal timestamps, for shake detection. */
let reversals = [];
let lastDragDx = 0;
let shookAt = 0;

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
  grab = {
    x: event.clientX,
    y: event.clientY,
    screenX: event.screenX,
    screenY: event.screenY,
    at: Date.now(),
  };
  dragging = false;
  reversals = [];
  lastDragDx = 0;
  machine.wake();
  invoke('set_drag', { active: true }).catch(reportError);
  event.preventDefault();
}

function onPointerMove(event) {
  if (!grab) return;
  if (!dragging) {
    const travelled = Math.hypot(event.screenX - grab.screenX, event.screenY - grab.screenY);
    if (travelled < DRAG_THRESHOLD_PX) return;
    const deliberate = travelled >= DRAG_SLOP_PX || Date.now() - grab.at >= DRAG_DWELL_MS;
    if (!deliberate) return;
    dragging = true;
    canvas.classList.add('dragging');
    machine.beginHold();
  }
  noteShake(event.screenX);
  queueMove(event.screenX - grab.x, event.screenY - grab.y);
}

/** Counts horizontal direction changes and fires once they cluster. */
function noteShake(screenX) {
  const dx = screenX - (grab.lastX ?? screenX);
  grab.lastX = screenX;
  if (Math.abs(dx) < 2) return;

  const now = Date.now();
  if (lastDragDx !== 0 && Math.sign(dx) !== Math.sign(lastDragDx)) reversals.push(now);
  lastDragDx = dx;

  reversals = reversals.filter((t) => now - t < SHAKE_WINDOW_MS);
  if (reversals.length < SHAKE_REVERSALS || now - shookAt < SHAKE_COOLDOWN_MS) return;

  shookAt = now;
  reversals = [];
  machine.shaken();
  dropCoins();
}

function onPointerUp(event) {
  if (!grab) return;
  if (canvas.hasPointerCapture(event.pointerId)) canvas.releasePointerCapture(event.pointerId);
  grab = null;
  invoke('set_drag', { active: false }).catch(reportError);
  if (!dragging) {
    // A poke on an armed companion is a strike; Claude can ask about both.
    if (machine.poke()) {
      const weapon = machine.strike();
      if (weapon === 'whip') playLash();
      playWhack();
      noteTutorial('strike');
      applyStrike(weapon).catch(reportError);
    } else {
      invoke('note_poke').catch(reportError);
      // The lesson is "poke me twice", so it only counts once the pet is
      // actually irritated — which is what the second poke inside 1.3 s does.
      if (companion.mode === 'irr') noteTutorial('poke');
    }
    return;
  }
  dragging = false;
  dragEndedAt = Date.now();
  canvas.classList.remove('dragging');
  machine.endHold();
  flushMove();
  noteTutorial('drag');
  // A practice drag is not a decision about where the pet lives.
  if (lastWindowPos && !tutorial) invoke('save_position', lastWindowPos).catch(reportError);
}

function onClick() {
  // Pointer-up already handled the poke; this only guards the stray click that
  // WebKit synthesises at the end of a drag.
  if (Date.now() - dragEndedAt < CLICK_SUPPRESS_MS) return;
}

function reportError(err) {
  console.error('[pixelpal]', err);
}

// ---------- the strike ----------

/** Plays the whip's 6-frame lash, or nothing for the other weapons. */
function playLash() {
  let frame = 0;
  lashCanvas.classList.add('visible');
  const ctx = lashCanvas.getContext('2d');
  const timer = setInterval(() => {
    ctx.clearRect(0, 0, lashCanvas.width, lashCanvas.height);
    if (frame >= LASH_FRAMES) {
      clearInterval(timer);
      lashCanvas.classList.remove('visible');
      return;
    }
    drawWhipLash(ctx, frame, 4);
    frame += 1;
  }, LASH_FRAME_MS);
}

function playWhack() {
  whackElement.classList.remove('visible');
  // Reflow, so re-striking inside 520 ms restarts the animation.
  void whackElement.offsetWidth;
  whackElement.classList.add('visible');
  setTimeout(() => whackElement.classList.remove('visible'), WHACK_MS);
}

/** Picks a level that is not the current one, so the dial visibly moves. */
function rerollEffort() {
  const options = EFFORTS.filter((level) => level !== effort);
  effort = options[Math.floor(Math.random() * options.length)];
  invoke('set_effort_level', { level: effort }).catch(reportError);
  machine.say(`⚡ EFFORT LEVEL → ${effort.toUpperCase()}`);
  return effort;
}

/**
 * Runs a landed strike's consequence.
 *
 * Melee types the weapon's prompt into the live session. THE GUN rolls 50/50
 * between ending the session and re-rolling effort; THE NERF always re-rolls.
 */
async function applyStrike(weapon) {
  invoke('note_strike').catch(reportError);

  // Sparring is sparring: the hit lands, the pet freaks out, and nothing
  // reaches the user's real session, terminal or effort dial.
  if (tutorial) {
    console.info('[pixelpal] sparring strike (not sent):', WEAPONS[weapon]?.prompt ?? weapon);
    return;
  }

  if (weapon === 'nerf') {
    rerollEffort();
    return;
  }

  if (weapon === 'gun') {
    if (Math.random() < 0.5) {
      // Destructive: always confirmed, every time, not just the first.
      const ok = await confirmKill();
      if (!ok) {
        machine.say('…lucky.');
        return;
      }
      invoke('strike_kill_session')
        .then(() => machine.say('⚠ SESSION TERMINATED'))
        .catch((err) => machine.say(String(err).slice(0, 60)));
    } else {
      machine.say('MISSED me. hit the effort dial.');
      setTimeout(rerollEffort, 900);
    }
    return;
  }

  const prompt = WEAPONS[weapon]?.prompt;
  if (!prompt) return;
  invoke('strike', { prompt })
    .then((how) => console.info('[pixelpal] strike:', how))
    .catch(reportError);
}

/** THE GUN really kills your session, so it asks every single time. */
async function confirmKill() {
  const { confirm } = window.__TAURI__.dialog;
  return confirm('A hit ends your running Claude Code session. Really shoot?', {
    title: 'THE GUN',
    kind: 'warning',
    okLabel: 'Shoot',
    cancelLabel: 'Cancel',
  });
}

// ---------- notifications ----------

/**
 * Posts a native banner and reports back what macOS did with it.
 *
 * The bubble, the wave and the ding are already handled by the mode machine —
 * this is the fourth channel from HANDOFF §4. When a Focus mode is detectably
 * on, the alert sound is pulled back so the pet does not talk over it; the
 * banner itself is always handed to macOS, which is the thing that actually
 * knows the user's Focus rules.
 */
function notifyNative(title, body) {
  invoke('notify_native', { title, body })
    .then((report) => {
      if (report?.focus_active) sfx.stopClatter();
      if (report?.error) console.info('[pixelpal] notification not shown:', report.error);
    })
    .catch(reportError);
}

/**
 * The two hook events HANDOFF §3a says are worth a macOS notification: Claude
 * finished, and Claude is waiting on you. Everything else is animation only —
 * a banner per tool call would be unusable.
 */
function announce(hook) {
  if (hook?.event === 'attention') {
    notifyNative('Claude needs you', hook.message ?? 'Waiting for your answer.');
  } else if (hook?.event === 'done') {
    notifyNative('Claude is done', hook.message ?? 'Your session finished a response.');
  }
}

// ---------- onboarding ----------

/**
 * Plays the overlay's part in the hiring process.
 *
 * The flow window has no companion of its own — the pet the user is being
 * introduced to is this one, on their real desktop — so every beat arrives here
 * as a small instruction. The `verb:payload` shape keeps the Rust side a plain
 * string relay with no knowledge of the companion's vocabulary.
 */
function applyOnboardingStep(step) {
  if (typeof step !== 'string') return;
  const [verb, ...rest] = step.split(':');
  const payload = rest.join(':');

  switch (verb) {
    case 'drop':
      // The parachute, for real, onto the real desktop.
      tutorial = true;
      awaitingLanding = true;
      machine.busy = false;
      machine.disarm({ silent: true });
      machine.setMode('land', 'incoming…');
      break;
    case 'land':
      // The casting call: every audition gets a landing, including a re-pick of
      // the character already hired.
      machine.setMode('land', 'wardrobe change!');
      break;
    case 'spar':
      tutorial = true;
      break;
    case 'mood':
      machine.setMood(payload);
      break;
    case 'say':
      machine.say(payload);
      break;
    case 'celebrate':
      machine.celebrate();
      break;
    case 'walk':
      // Rust moves the window; this is only the leg animation, held so no idle
      // timer interrupts it. The ceiling is the walk's own maximum plus a
      // beat — if the "arrived" event is ever lost, the pet is unresponsive for
      // a second, not for a minute.
      machine.hold('walk', WALK_HOLD_MS);
      break;
    case 'arrived':
      machine.holdUntil = 0;
      machine.setMode('idle');
      break;
    case 'finished':
      tutorial = false;
      awaitingLanding = false;
      break;
    default:
      break;
  }
}

// ---------- easter eggs (HANDOFF §8) ----------

/**
 * Reactions driven by *what* Claude did, not just that it did something.
 *
 * The flags are set by `pixelpal-emit`, which already reads the hook payload
 * for the error check — nothing extra is inspected, stored or sent. These run
 * before the ordinary hook handling so the egg wins the frame; `applyHookEvent`
 * then sets the resting mode underneath it.
 */
function applyEasterEggs(hook) {
  if (!hook) return;

  // `rm -rf` in a tool call: the pet keels over.
  if (hook.danger) {
    machine.faint();
    return;
  }

  // A prompt that said "please".
  if (hook.polite) machine.thank();

  // Every prompt is counted; the hundredth throws a party.
  if (hook.event === 'prompt') {
    invoke('note_prompt')
      .then((tally) => {
        if (tally?.party) {
          machine.party();
          dropConfetti();
        }
      })
      .catch(reportError);
  }

  // A new session is a chance for the cat's daily cameo — even when the cat is
  // not the hired character. Rust decides whether a day has actually rolled.
  if (hook.event === 'session_start') invoke('maybe_cat_walk').catch(reportError);
}

/** Confetti for the hundredth prompt, and coins for a shaken pet. */
function scatter(count, colors, className) {
  const box = document.getElementById('scatter');
  box.replaceChildren();
  for (let i = 0; i < count; i += 1) {
    const piece = document.createElement('span');
    piece.className = className;
    piece.style.left = `${8 + ((i * 29) % 84)}%`;
    piece.style.background = colors[i % colors.length];
    piece.style.animationDuration = `${1.1 + (i % 4) * 0.25}s`;
    piece.style.animationDelay = `${(i % 5) * 0.08}s`;
    box.append(piece);
  }
  setTimeout(() => box.replaceChildren(), 3000);
}

const dropConfetti = () =>
  scatter(18, ['#e8734a', '#f2c464', '#6fa8dc', '#e8638c', '#9ce8a0'], 'confetti');
const dropCoins = () => scatter(8, ['#f2c464', '#e8a33c'], 'coin');

/** Arms the last weapon, or cycles to the next one if already armed. */
function quickDraw() {
  const next = machine.armed
    ? WEAPON_KEYS[(WEAPON_KEYS.indexOf(machine.armed) + 1) % WEAPON_KEYS.length]
    : lastWeapon;
  lastWeapon = next;
  machine.arm(next);
}

// ---------- boot ----------

async function boot() {
  const state = await invoke('load_overlay_state');
  sfx = new Sfx({ muted: state.sound_muted ?? false });

  companion = new Companion(canvas, state.character);
  machine = new CompanionMachine({
    companion,
    bubble: new Bubble(bubbleElement),
    onArmedChange: renderArmed,
    sfx,
  });
  // Every launch is a parachute drop (HANDOVER §3: land plays once on app open).
  machine.setMode('land');
  companion.paint();
  reportHitRect();

  setInterval(() => {
    machine.tick();
    reportHitRect();
    reportMood();
    // The drop step waits on the real parachute, not on a guessed duration.
    if (awaitingLanding && companion.mode !== 'land') {
      awaitingLanding = false;
      noteTutorial('landed');
    }
  }, TICK_MS);

  paintTools();

  hotzone.addEventListener('pointerenter', () => setHovering(true));
  hotzone.addEventListener('pointerleave', () => {
    if (!dragging) setHovering(false);
  });
  for (const button of toolsElement.querySelectorAll('.tool')) {
    button.addEventListener('click', () => {
      invoke('open_console', { kind: button.dataset.console }).catch(reportError);
    });
  }

  canvas.addEventListener('pointerdown', onPointerDown);
  canvas.addEventListener('pointermove', onPointerMove);
  canvas.addEventListener('pointerup', onPointerUp);
  canvas.addEventListener('pointercancel', onPointerUp);
  canvas.addEventListener('click', onClick);

  await listen(EVENT_CHARACTER, (event) => machine.switchTo(event.payload));
  await listen(EVENT_ARM, (event) => machine.arm(event.payload));
  await listen(EVENT_MUTE, (event) => sfx.setMuted(event.payload));
  await listen(EVENT_HOOK, (event) => {
    // While the hiring process is running it owns the companion. Quest 1
    // installs the hooks, so a session running in another window starts pushing
    // think/work/land the moment onboarding is mid-flow — and a pet that
    // re-parachutes during the paperwork, or looks busy when the card says it
    // should look nervous, reads as broken. Banners still go out; only the
    // animation is deferred to the flow.
    if (!tutorial) {
      applyEasterEggs(event.payload);
      machine.applyHookEvent(event.payload);
    }
    announce(event.payload);
  });
  await listen(EVENT_MCP, (event) => {
    machine.applyMcpCall(event.payload);
    if (event.payload?.tool === 'notify') {
      notifyNative(event.payload.args?.title ?? 'PixelPal', event.payload.args?.body ?? '');
    }
  });

  // The WebView's own context menu has no place on a desktop pet. Quitting
  // lives in the tray now, so right-clicking the pet does nothing at all.
  document.addEventListener('contextmenu', (event) => event.preventDefault());

  // W quick-draws the last weapon, then cycles. This path only fires while the
  // overlay itself has key focus, which it almost never does — the click-through
  // overlay is deliberately non-focusable. The system-wide tap below is the one
  // that makes bare W work from your terminal.
  document.addEventListener('keydown', (event) => {
    if (event.key !== 'w' && event.key !== 'W') return;
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    // Stand down while the global tap is running, or one physical press runs
    // both paths — arming and then immediately cycling one weapon past what
    // was asked for.
    if (keytapRunning) return;
    // The browser repeats keydown while a key is held; the tap filters its own
    // auto-repeats, so this path has to filter its own too.
    if (event.repeat) return;
    quickDraw();
  });

  // The opt-in key tap (Input Monitoring): every keystroke bounces the pet on
  // its keycap, and a bare W reaches through from whatever app you are typing in.
  keytapRunning = await invoke('keytap_enabled').catch(() => false);
  await listen(EVENT_KEYTAP, (event) => {
    keytapRunning = Boolean(event.payload);
  });
  await listen(EVENT_KEYSTROKE, () => machine.noteKeystroke());
  await listen(EVENT_QUICKDRAW, () => quickDraw());

  // The hiring process drives the pet through this one channel (M7).
  await listen(EVENT_ONBOARDING, (event) => applyOnboardingStep(event.payload));
}

boot().catch(reportError);

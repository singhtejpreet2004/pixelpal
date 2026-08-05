// Onboarding — "THE HIRING PROCESS" (HANDOFF §7), ported from
// docs/reference/Onboarding Prototype.dc.html.
//
// Two things differ from the prototype, both because this one is real:
//
// 1. The companion is the actual overlay window, not a canvas in this page. So
//    every beat that the prototype animated locally is instead an instruction
//    sent to the overlay (`onboarding_step`), and every sparring exercise is
//    performed on the real pet and reported back (`pixelpal://tutorial`).
// 2. The mock macOS permission dialogs are gone. macOS shows its own now, and
//    a grant that does not take is reported honestly with a way to fix it,
//    rather than being simulated as a success.
//
// Everything the companion says is verbatim from the prototype.

import { drawFrame, drawIdle } from './sprites.js';
import { CHARACTERS, CHARACTER_KEYS } from './characters.js';

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

/** Order of the flow; also the order of the progress dots. */
const STEPS = ['boot', 'drop', 'cast', 'perm', 'spar', 'done'];

/** Sprite preview size in the casting call, at the authored 64-cell grid. */
const PREVIEW_CELL = 1;
/** `irr` frame 6 (index 5) is the sulk the rejected candidates hold. */
const SULK_FRAME = 5;
const STAT_MAX = 5;

/** How long a successful quest's result is left on screen before advancing. */
const QUEST_ADVANCE_MS = 1400;
/** The graduation countdown, per the prototype's "OPENING CLAUDE IN 5 SECONDS". */
const LAUNCH_DELAY_MS = 5000;
/** Interactive regions are re-measured on the companion's master tick. */
const HIT_RECT_MS = 150;
/** Liveness ping; Rust frees the screen if these stop arriving (onboarding.rs). */
const HEARTBEAT_MS = 1000;
/** Floor between focus grabs, so a refusal cannot become a focus fight. */
const FOCUS_RECLAIM_MS = 400;

/**
 * The four permission quests, as employment paperwork.
 *
 * `title`, `why` and `snippet` are verbatim from the prototype. `command` is
 * what actually happens — the prototype had nothing behind these — and `pane`
 * is the System Settings pane to offer when macOS declines to ask again.
 */
const QUESTS = [
  {
    key: 'hooks',
    title: 'QUEST 1 · LET ME WATCH THE TERMINAL',
    why: 'Installs Claude Code hooks so I can mirror what Claude is doing — parachute on session start, lightbulb while it thinks, laptop mode while it runs tools.',
    snippet: 'hooks: SessionStart / PreToolUse / Stop\n→ pixelpal-emit <event>   (~/.claude/settings.json)',
    react: 'work',
    command: 'install_hooks',
    pane: null,
    granted: null,
  },
  {
    key: 'notifications',
    title: 'QUEST 2 · GIVE ME A VOICE',
    why: 'Notification permission. When Claude finishes a task or needs you, I deliver it — bubble, jump, sound, and a real macOS notification.',
    snippet: 'UNUserNotificationCenter.requestAuthorization(\n  options: [.alert, .sound])',
    react: 'think',
    command: 'quest_notifications',
    pane: 'notifications',
    granted: null,
  },
  {
    key: 'accessibility',
    title: 'QUEST 3 · LET ME TYPE (FOR THE WHIP)',
    why: 'Accessibility permission. When you strike me with a weapon, I type the demand straight into your live Claude Code session. I am… not thrilled about this one.',
    snippet: 'AXIsProcessTrustedWithOptions(...)\nfallback: tmux send-keys -t claude',
    react: 'scared',
    command: 'quest_accessibility',
    pane: 'accessibility',
    granted: null,
  },
  {
    key: 'mcp',
    title: 'QUEST 4 · INSTALL & LINK THE MCP SERVER',
    why: 'Registers my MCP server with Claude Code, so Claude itself can talk to me: make me speak, change my mood, celebrate, deliver notifications — and hear about it when you hit me.',
    snippet: 'claude mcp add pixelpal ~/.pixelpal/bin/pixelpal-mcp\n✓ say · set_mood · notify · celebrate · get_companion_status',
    react: 'think',
    command: 'install_mcp',
    pane: null,
    granted: null,
  },
];

/** The companion's reaction to each quest outcome (prototype `permResolve`). */
const QUEST_LINES = {
  accessibility: '…I signed it. under duress.',
  mcp: 'linked. Claude can boss me around now too.',
};
const REFUSED_LINE = 'fair. that one greys out.';

/** The sparring checklist, verbatim from the prototype. */
const EXERCISES = [
  { key: 'poke', label: 'Poke me twice (irritation)' },
  { key: 'weapon', label: 'Press W (arm the whip)' },
  { key: 'strike', label: 'Click me while armed (strike)' },
  { key: 'drag', label: 'Drag me somewhere I look employed' },
];

const CONFETTI_COLORS = ['#e8734a', '#f2c464', '#6fa8dc', '#e8638c', '#9ce8a0'];
const CONFETTI_COUNT = 26;

const el = (id) => document.getElementById(id);

const state = {
  step: 'boot',
  who: 'nerd',
  landed: false,
  questIndex: 0,
  done: Object.fromEntries(EXERCISES.map((e) => [e.key, false])),
  /** True when the user finished sparring rather than bailing out. */
  graduated: false,
};

let launchTimer = null;
let advanceTimer = null;
let lastHitKey = '';
let lastFocusAt = 0;
/**
 * True only while the flow is on screen.
 *
 * Tauri creates this window at launch and hides it, so this page is loaded and
 * running for the entire life of the app whether or not anyone is being
 * onboarded. Nothing here — heartbeats, hit-rects, key handling — may do
 * anything until the window is actually shown.
 */
let active = false;

const reportError = (err) => console.error('[pixelpal]', err);

// ---------- talking to the pet ----------

/** Sends one instruction to the overlay. See onboarding.rs for the protocol. */
function tell(step) {
  invoke('onboarding_step', { step }).catch(reportError);
}

const setMood = (mood) => tell(`mood:${mood}`);
const say = (text) => tell(`say:${text}`);

// ---------- interactive regions ----------

/**
 * Reports every visible card to Rust so the cursor can reach it, and so it can
 * reach the desktop — and the real pet — everywhere else.
 *
 * The regions are genuinely disjoint (a card in the middle of the screen, the
 * step dots in a corner), which is why this sends a list rather than the single
 * union rect the overlay uses.
 */
function reportHitRects() {
  if (!active) return;
  const rects = [];
  for (const node of document.querySelectorAll('.hit')) {
    if (node.hidden || node.offsetParent === null) continue;
    const box = node.getBoundingClientRect();
    if (box.width <= 0 || box.height <= 0) continue;
    rects.push({ x: box.x, y: box.y, width: box.width, height: box.height });
  }

  // Cheap change detection: this runs on every tick and each call crosses the
  // IPC boundary.
  const key = rects.map((r) => `${r.x}:${r.y}:${r.width}:${r.height}`).join('|');
  if (key === lastHitKey) return;
  lastHitKey = key;
  invoke('set_hit_rects', { rects }).catch(reportError);
}

// ---------- step machine ----------

function showStep(step) {
  state.step = step;
  for (const name of STEPS) {
    const node = el(name);
    if (node) node.hidden = name !== step;
  }
  el('target').hidden = !(step === 'drop' && !state.landed);
  // The boot screen is opaque and covers everything, so the dots and SKIP ALL
  // are behind it — leaving them "visible" would report a region that is
  // clickable but cannot be seen.
  el('chrome').hidden = step === 'boot';
  renderDots();
  reportHitRects();
}

function renderDots() {
  const dots = el('dots');
  dots.replaceChildren();
  for (const name of STEPS) {
    const dot = document.createElement('span');
    if (name === state.step) dot.className = 'current';
    dots.append(dot);
  }
}

// ---------- step 0: boot ----------

function startFlow() {
  if (state.step !== 'boot') return;
  state.landed = false;
  showStep('drop');
  positionTarget().catch(reportError);
  // The overlay parachutes in for real; the canopy is drawn by the `land`
  // frames in sprites.js, so this is just a mode change on the actual pet.
  tell('drop');
}

// ---------- step 1: the drop ----------

/** Flashes the landing zone over wherever the overlay window actually is. */
async function positionTarget() {
  const frame = await invoke('onboarding_overlay_frame');
  const target = el('target');
  if (!frame) {
    target.hidden = true;
    return;
  }
  // The sprite stands at the bottom of its window, so the zone goes under its
  // feet rather than around the whole (mostly empty) overlay rectangle.
  target.style.left = `${frame.x + frame.width / 2 - 66}px`;
  target.style.top = `${frame.y + frame.height - 22}px`;
  target.hidden = state.step !== 'drop' || state.landed;
}

function noteLanded() {
  if (state.step !== 'drop' || state.landed) return;
  state.landed = true;
  el('target').hidden = true;
  el('drop-continue').hidden = false;
  reportHitRects();
}

// ---------- step 2: casting call ----------

function renderCast() {
  const grid = el('cast-grid');
  grid.replaceChildren();

  for (const key of CHARACTER_KEYS) {
    const entry = CHARACTERS[key];
    const button = document.createElement('button');
    button.className = key === state.who ? 'pick selected' : 'pick';
    button.dataset.who = key;

    const canvas = document.createElement('canvas');
    canvas.width = 64;
    canvas.height = 64;
    button.append(canvas);

    // Built node by node rather than with innerHTML — same rule as the
    // consoles: a panel that renders markup is a panel waiting to render
    // someone else's.
    const text = document.createElement('div');
    const name = document.createElement('div');
    name.className = 'name';
    name.textContent = entry.name;
    const desc = document.createElement('div');
    desc.className = 'desc';
    desc.textContent = entry.desc;
    const stat = document.createElement('div');
    stat.className = 'stat';
    const label = document.createElement('span');
    label.className = 'label';
    label.textContent = 'STRONG SUIT';
    const value = document.createElement('span');
    value.textContent = `${entry.stat} ${'▮'.repeat(entry.lvl)}${'▯'.repeat(STAT_MAX - entry.lvl)}`;
    stat.append(label, value);
    text.append(name, desc, stat);
    button.append(text);

    button.addEventListener('click', () => pickCharacter(key));
    grid.append(button);
  }

  paintCast();
}

/** The chosen one stands ready; the rejected ones sulk (HANDOFF §7 step 3). */
function paintCast() {
  for (const button of el('cast-grid').querySelectorAll('.pick')) {
    const key = button.dataset.who;
    button.classList.toggle('selected', key === state.who);
    const ctx = button.querySelector('canvas').getContext('2d');
    ctx.clearRect(0, 0, 64, 64);
    if (key === state.who) drawIdle(ctx, key, false, PREVIEW_CELL);
    else drawFrame(ctx, key, 'irr', SULK_FRAME, PREVIEW_CELL);
  }
}

function pickCharacter(key) {
  state.who = key;
  paintCast();
  // Through the same path as the tray, so the menu-bar face, the checkmark and
  // state.json all move together.
  //
  // The landing is asked for explicitly rather than relying on the character
  // switch to trigger it: re-picking whoever is already hired is a no-op for
  // the mode machine, and in the casting call every pick has to audition.
  invoke('choose_character', { who: key })
    .then(() => tell('land'))
    .catch(reportError);
}

// ---------- step 3: paperwork ----------

function renderQuest() {
  const quest = QUESTS[state.questIndex];
  el('perm-count').textContent = `${state.questIndex + 1}/${QUESTS.length}`;
  el('perm-title').textContent = quest.title;
  el('perm-why').textContent = quest.why;
  el('perm-snippet').textContent = quest.snippet;

  const result = el('perm-result');
  result.hidden = true;
  result.textContent = '';
  result.className = 'result';

  el('perm-settings').hidden = true;
  el('perm-grant').textContent = 'GRANT ▸';
  el('perm-grant').disabled = false;
  el('perm-skip').textContent = 'SKIP';
  el('perm-skip').disabled = false;

  renderTicks();
  setMood(quest.react);
  reportHitRects();
}

function renderTicks() {
  const ticks = el('perm-ticks');
  ticks.replaceChildren();
  for (const quest of QUESTS) {
    const span = document.createElement('span');
    if (quest.granted === true) {
      span.textContent = '✓ granted';
      span.style.color = 'var(--ok)';
    } else if (quest.granted === false) {
      span.textContent = '– skipped';
      span.style.color = 'var(--dim)';
    } else if (quest.granted === 'denied') {
      span.textContent = '✗ denied';
      span.style.color = 'var(--rust)';
    } else {
      span.textContent = '· pending';
      span.style.color = '#b8a98c';
    }
    ticks.append(span);
  }
}

async function grantQuest() {
  const quest = QUESTS[state.questIndex];
  el('perm-grant').disabled = true;
  el('perm-skip').disabled = true;

  const result = el('perm-result');
  result.hidden = false;
  result.className = 'result';
  result.textContent = 'asking macOS…';

  try {
    const detail = await invoke(quest.command);
    quest.granted = true;
    result.className = 'result ok';
    result.textContent = describe(detail);
    renderTicks();
    if (QUEST_LINES[quest.key]) say(QUEST_LINES[quest.key]);
    clearTimeout(advanceTimer);
    advanceTimer = setTimeout(advanceQuest, QUEST_ADVANCE_MS);
  } catch (err) {
    // Not a skip: the user tried and macOS said no, or said nothing at all
    // because it had already been asked. Offer the way to fix it by hand.
    quest.granted = 'denied';
    result.className = 'result bad';
    result.textContent = describe(err);
    renderTicks();
    say(REFUSED_LINE);
    el('perm-grant').textContent = 'TRY AGAIN';
    el('perm-grant').disabled = false;
    el('perm-skip').textContent = 'CONTINUE ▸';
    el('perm-skip').disabled = false;
    el('perm-settings').hidden = !quest.pane;
    reportHitRects();
  }
}

/** Rust hands back either a string or a small report object. */
function describe(value) {
  if (typeof value === 'string') return value;
  if (value && typeof value === 'object') {
    if (value.settings_path) return `written to ${value.settings_path}`;
    if (value.message) return String(value.message);
  }
  return String(value);
}

function skipQuest() {
  const quest = QUESTS[state.questIndex];
  // CONTINUE after a denial keeps the denial; SKIP records a skip.
  if (quest.granted !== 'denied') {
    quest.granted = false;
    say(REFUSED_LINE);
  }
  advanceQuest();
}

function advanceQuest() {
  clearTimeout(advanceTimer);
  if (state.questIndex < QUESTS.length - 1) {
    state.questIndex += 1;
    renderQuest();
    return;
  }
  startSparring();
}

// ---------- step 4: sparring ----------

function startSparring() {
  showStep('spar');
  renderExercises();
  // Tutorial mode: the pet stops persisting drags and, crucially, stops typing
  // into your real session when it is struck (HANDOFF §7 step 5 — the demo
  // strike is a sandbox, not a live prompt).
  tell('spar');
  setMood('idle');
  say('okay. training time. try to poke me.');
}

function renderExercises() {
  const list = el('spar-tasks');
  list.replaceChildren();
  for (const exercise of EXERCISES) {
    const row = document.createElement('div');
    row.className = state.done[exercise.key] ? 'task done' : 'task';
    const mark = document.createElement('span');
    mark.className = 'mark';
    mark.textContent = state.done[exercise.key] ? '▣' : '▢';
    const label = document.createElement('span');
    label.textContent = exercise.label;
    row.append(mark, label);
    list.append(row);
  }
  el('spar-graduate').hidden = !EXERCISES.every((e) => state.done[e.key]);
  reportHitRects();
}

function noteExercise(kind) {
  if (state.step !== 'spar') return;
  // Clicking or dragging the pet can hand keyboard focus to the overlay, and
  // the next exercise is "press W". Take it back after every interaction so the
  // checklist cannot become impossible to finish.
  reclaimFocus();
  if (!(kind in state.done) || state.done[kind]) return;
  state.done[kind] = true;
  renderExercises();
}

/**
 * Re-asserts keyboard focus, rate-limited.
 *
 * Only ever during sparring — the flow is modal by then, and stealing focus at
 * any other time would be rude. The rate limit stops a focus fight if macOS
 * declines to hand it over.
 */
function reclaimFocus() {
  if (state.step !== 'spar') return;
  const now = Date.now();
  if (now - lastFocusAt < FOCUS_RECLAIM_MS) return;
  lastFocusAt = now;
  invoke('onboarding_focus').catch(reportError);
}

// ---------- graduation ----------

function graduate() {
  state.graduated = true;
  finishFlow();
}

/** SKIP ALL: end the flow, but do not also throw a terminal at the user. */
function skipAll() {
  state.graduated = false;
  finishFlow();
}

function finishFlow() {
  showStep('done');
  renderSummary();
  say('see you in the menu bar.');

  el('done-countdown').hidden = !state.graduated;
  el('done-note').hidden = !state.graduated;
  el('done-stay').hidden = !state.graduated;
  el('done-close').hidden = state.graduated;
  reportHitRects();

  if (!state.graduated) {
    // Bailing out is not an achievement. No confetti, no victory dance.
    el('confetti').replaceChildren();
    return;
  }

  dropConfetti();
  tell('celebrate');
  clearTimeout(launchTimer);
  launchTimer = setTimeout(() => closeFlow(true), LAUNCH_DELAY_MS);
}

/**
 * Cancels the auto-launch but leaves the card up.
 *
 * The countdown opens a terminal and, the first time, triggers a macOS
 * Automation prompt — so it has to be stoppable by someone who just wants the
 * pet and not a new terminal window.
 */
function stayHere() {
  clearTimeout(launchTimer);
  launchTimer = null;
  el('done-countdown').hidden = true;
  el('done-note').hidden = true;
  el('done-stay').hidden = true;
  el('done-close').hidden = false;
  reportHitRects();
}

/**
 * The prototype could claim "Hooks installed, MCP linked" unconditionally
 * because nothing was really installed. Here the same line has to be true, so
 * it is assembled from what the quests actually did.
 */
function renderSummary() {
  const granted = QUESTS.filter((q) => q.granted === true).map((q) => q.key);
  const missing = QUESTS.filter((q) => q.granted !== true).map((q) => q.key);
  const parts = ['Onboarding done. I live in the menu bar now (watch it blink).'];
  if (granted.length) parts.push(`Granted: ${granted.join(', ')}.`);
  if (missing.length) {
    parts.push(`Still pending: ${missing.join(', ')} — the tray menu can set these up any time.`);
  }
  el('done-body').textContent = parts.join(' ');
}

function dropConfetti() {
  const box = el('confetti');
  box.replaceChildren();
  // The prototype's exact spread, so graduation looks the same as the mock-up.
  for (let i = 0; i < CONFETTI_COUNT; i += 1) {
    const piece = document.createElement('span');
    piece.style.left = `${3 + ((i * 37) % 94)}%`;
    piece.style.background = CONFETTI_COLORS[i % CONFETTI_COLORS.length];
    piece.style.animationDuration = `${2.2 + (i % 5) * 0.5}s`;
    piece.style.animationDelay = `${(i % 7) * 0.25}s`;
    box.append(piece);
  }
}

function closeFlow(launch, remember = true) {
  clearTimeout(launchTimer);
  active = false;
  invoke('onboarding_finish', { launch, remember })
    .then((message) => {
      if (message) console.info('[pixelpal]', message);
    })
    .catch(reportError);
}

function replay() {
  clearTimeout(launchTimer);
  clearTimeout(advanceTimer);
  state.landed = false;
  state.questIndex = 0;
  state.graduated = false;
  for (const quest of QUESTS) quest.granted = null;
  for (const key of Object.keys(state.done)) state.done[key] = false;
  el('confetti').replaceChildren();
  el('drop-continue').hidden = true;
  tell('finished');
  showStep('boot');
}

// ---------- boot ----------

async function boot() {
  const persisted = await invoke('load_overlay_state');
  state.who = persisted.character ?? 'nerd';

  // Checked before the flow starts, not at a quest: two of the four quests are
  // meaningless without Claude Code, and the user should know that before
  // granting anything rather than after.
  invoke('claude_code_installed')
    .then((installed) => {
      el('boot-warning').hidden = installed;
    })
    .catch(reportError);

  renderCast();
  renderExercises();
  // renderQuest() is deliberately not called here: it puts the pet into the
  // quest's reaction mood, and nothing should touch the companion until the
  // user has actually started the flow.
  renderTicks();
  showStep('boot');

  el('boot').addEventListener('click', startFlow);
  el('drop-continue').addEventListener('click', () => showStep('cast'));
  el('cast-hire').addEventListener('click', () => {
    showStep('perm');
    renderQuest();
  });
  el('perm-grant').addEventListener('click', () => grantQuest().catch(reportError));
  el('perm-skip').addEventListener('click', skipQuest);
  el('perm-settings').addEventListener('click', () => {
    invoke('open_privacy_settings', { pane: QUESTS[state.questIndex].pane }).catch(reportError);
  });
  el('spar-graduate').addEventListener('click', graduate);
  el('done-replay').addEventListener('click', replay);
  el('done-stay').addEventListener('click', stayHere);
  el('done-close').addEventListener('click', () => closeFlow(false));
  el('skip-all').addEventListener('click', skipAll);

  document.addEventListener('keydown', (event) => {
    if (!active) return;
    // The escape hatch. This window is full-screen, always-on-top and has no
    // title bar, so it must be dismissible from the keyboard no matter which
    // step wedged — matching the console window, which already closes on Esc.
    if (event.key === 'Escape') {
      state.graduated = false;
      // "Not now", not "never": the flow returns on the next launch.
      closeFlow(false, false);
      return;
    }
    if (state.step === 'boot') {
      startFlow();
      return;
    }
    // The sparring lesson asks for W. The system-wide key tap delivers it from
    // anywhere, but that permission is skippable — so this window handles W
    // too, and the exercise ticks either way.
    if (state.step !== 'spar') return;
    if (event.key !== 'w' && event.key !== 'W') return;
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    invoke('arm_weapon', { weapon: 'whip' }).catch(reportError);
  });

  // The pet reports its own milestones: the landing, and each exercise done.
  await listen('pixelpal://tutorial', (event) => {
    if (event.payload === 'landed') noteLanded();
    else noteExercise(event.payload);
  });

  // Re-shown by the tray for a replay: start from the top and re-measure, since
  // the window may now be covering a different display.
  await listen('pixelpal://onboarding-open', activate);

  setInterval(reportHitRects, HIT_RECT_MS);
  // Proof of life, but only while the flow is up. If these stop, Rust releases
  // the cursor and then closes the window — this page owns the whole screen and
  // must not be able to keep it.
  setInterval(() => {
    if (active) invoke('onboarding_heartbeat').catch(reportError);
  }, HEARTBEAT_MS);
  // Losing focus during sparring means the pet took it; take it back.
  window.addEventListener('blur', reclaimFocus);
  window.addEventListener('resize', () => {
    reportHitRects();
    if (state.step === 'drop') positionTarget().catch(reportError);
  });

  document.addEventListener('contextmenu', (event) => event.preventDefault());

  // The event above can be emitted before this page finished loading — on a
  // fresh install the window is shown during Rust's setup. Asking directly
  // covers that race; without it the flow would load but never wake up.
  if (await invoke('onboarding_visible')) activate();
}

/** Wakes the flow up and starts it from the top. */
function activate() {
  active = true;
  replay();
  lastHitKey = '';
  reportHitRects();
}

boot().catch(reportError);

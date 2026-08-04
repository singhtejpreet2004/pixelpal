// The companion's mode machine, ported frame-for-frame from HANDOVER §3-4 and
// the chat prototype's tick(). Every timing below is verbatim from the spec —
// they are what makes the pet feel alive, so none of them are "roughly".
//
// Modes: land · idle · think · work · irr · scared · freak · sleep · held ·
// break · hop. The renderer (companion.js) knows how to draw each one; this
// file owns when.

import { CHARACTERS, QUIPS, WEAPONS } from './characters.js';
import { BUBBLE_MS, QUIP_MS } from './bubble.js';

/** `land` plays once over 7 ticks, then the hello bubble. */
const LAND_TICKS = 7;
/** Irritation decays this long after the last poke. */
const IRR_RECOVER_MS = 1800;
/** Back to idle this long after the last keystroke. */
const HOP_RELEASE_MS = 900;
/** A cigarette / makeup / grooming break lasts this long... */
const BREAK_LENGTH_MS = 4800;
/** ...and happens randomly every 14-34 s of idling... */
const BREAK_MIN_GAP_MS = 14000;
const BREAK_GAP_JITTER_MS = 20000;
/** ...but never right on top of something the user just did. */
const BREAK_MIN_IDLE_MS = 4000;
/** Idle mutters every 9-25 s. */
const QUIP_MIN_GAP_MS = 9000;
const QUIP_GAP_JITTER_MS = 16000;
/** Two pokes inside this window = irritation. */
const POKE_WINDOW_MS = 1300;
const POKES_TO_IRRITATE = 2;
/** Weapons auto-disarm 5 s after arming or striking. */
const DISARM_MS = 5000;
/** Default sleepDelay prop (5-60 s, default 25). */
export const DEFAULT_SLEEP_DELAY_MS = 25000;
/** Grace period before the first quip / break after boot. */
const FIRST_QUIP_DELAY_MS = 8000;
const FIRST_BREAK_DELAY_MS = 14000;

// Hook-driven one-shots. HANDOVER fixes no duration for these (they don't exist
// in the chat demo, where a reply's length sets the pace), so they are tuned to
// read clearly at the 150 ms tick: long enough to register, short enough that
// the pet is back to work before you look away.
const CELEBRATE_MS = 2400;
/** How long `freak` runs after a hit, before the pet composes itself. */
const STRUCK_MS = 1500;
const PANIC_MS = 1200;

/** Moods `set_mood` accepts (HANDOFF §3b). */
const MCP_MOODS = ['idle', 'think', 'work', 'sleep', 'irr', 'scared', 'celebrate'];

const pick = (list) => list[Math.floor(Math.random() * list.length)];

export class CompanionMachine {
  /**
   * @param {object} options
   * @param {import('./companion.js').Companion} options.companion renderer
   * @param {import('./bubble.js').Bubble} options.bubble speech bubble
   * @param {number} [options.sleepDelayMs]
   * @param {(weapon: string|null) => void} [options.onArmedChange]
   */
  constructor({ companion, bubble, sleepDelayMs = DEFAULT_SLEEP_DELAY_MS, onArmedChange }) {
    this.companion = companion;
    this.bubble = bubble;
    this.sleepDelayMs = sleepDelayMs;
    this.onArmedChange = onArmedChange ?? (() => {});

    const now = Date.now();
    this.lastAct = now;
    this.lastPoke = 0;
    this.lastKeyAt = 0;
    this.pokes = [];
    this.bubbleUntil = 0;
    this.nextQuipAt = now + FIRST_QUIP_DELAY_MS;
    this.nextBreakAt = now + FIRST_BREAK_DELAY_MS;
    this.breakUntil = 0;

    /** Set while Claude is working (driven by hooks in M3). */
    this.busy = false;
    this.busyMode = 'think';
    /** Currently armed weapon key, or null. */
    this.armed = null;
    this.disarmTimer = null;
    /** Mode to return to after a drag. */
    this.heldFrom = null;
    /** While set, a one-shot animation owns the pet and blocks transitions. */
    this.holdUntil = 0;
  }

  get character() {
    return this.companion.who;
  }

  say(text, ms = BUBBLE_MS) {
    this.bubbleUntil = ms === 0 ? Infinity : Date.now() + ms;
    this.bubble.show(text);
  }

  setMode(mode, text, ms) {
    this.companion.setMode(mode);
    if (text !== undefined) this.say(text, ms);
  }

  /** The mode to fall back to when nothing special is happening. */
  restingMode() {
    if (this.busy) return this.busyMode;
    return this.armed ? 'scared' : 'idle';
  }

  /** One master tick: advance the frame, run transitions, paint once. */
  tick() {
    const now = Date.now();
    const mode = this.companion.mode;
    const { armed } = this;
    this.companion.advance();

    if (this.bubble.visible && now > this.bubbleUntil) this.bubble.clear();

    // A one-shot (celebrate, panic) owns the pet until it expires — no quips,
    // no breaks, no sleeping through your own celebration.
    if (this.holdUntil) {
      if (now > this.holdUntil) {
        this.holdUntil = 0;
        this.setMode(this.restingMode());
      }
      this.companion.paint();
      return;
    }

    if (mode === 'idle' && !this.busy && !armed && !this.bubble.visible && now > this.nextQuipAt) {
      this.nextQuipAt = now + QUIP_MIN_GAP_MS + Math.random() * QUIP_GAP_JITTER_MS;
      this.say(pick(QUIPS[this.character]), QUIP_MS);
    }

    if (mode === 'land' && this.companion.frame >= LAND_TICKS) {
      this.setMode('idle', CHARACTERS[this.character].hello);
    } else if (mode === 'irr' && now - this.lastPoke > IRR_RECOVER_MS) {
      this.setMode(this.busy ? this.busyMode : 'idle', '…forgiven');
    } else if (mode === 'hop' && now - this.lastKeyAt > HOP_RELEASE_MS) {
      this.setMode('idle');
    } else if (mode === 'break' && now > this.breakUntil) {
      this.nextBreakAt = now + BREAK_MIN_GAP_MS + Math.random() * BREAK_GAP_JITTER_MS;
      this.lastAct = now;
      this.setMode('idle');
    } else if (
      mode === 'idle' &&
      !this.busy &&
      !armed &&
      now > this.nextBreakAt &&
      now - this.lastAct > BREAK_MIN_IDLE_MS
    ) {
      this.breakUntil = now + BREAK_LENGTH_MS;
      this.setMode('break', CHARACTERS[this.character].breakSay);
    } else if (mode === 'idle' && armed) {
      this.setMode('scared');
    } else if (mode === 'scared' && !armed && !this.busy) {
      this.setMode('idle');
    } else if (mode === 'idle' && !this.busy && !armed && now - this.lastAct > this.sleepDelayMs) {
      this.setMode('sleep', 'zzz…', 0);
    }

    this.companion.paint();
  }

  // ---------- interactions ----------

  /** A click on the sprite. Returns true if it was consumed as a strike. */
  poke() {
    const now = Date.now();
    this.lastAct = now;
    this.lastPoke = now;
    if (this.companion.mode === 'land') return false;
    if (this.armed) return true; // the strike itself is M5
    if (this.companion.mode === 'sleep') {
      this.setMode('idle', 'hey. I was napping.');
      return false;
    }
    this.pokes = this.pokes.filter((t) => now - t < POKE_WINDOW_MS);
    this.pokes.push(now);
    if (this.pokes.length >= POKES_TO_IRRITATE) this.setMode('irr', 'HEY. personal space.');
    return false;
  }

  /** Any input at all counts as activity and wakes a sleeping pet. */
  wake() {
    this.lastAct = Date.now();
    if (this.companion.mode === 'sleep') this.setMode('idle', '!! awake. who did that.');
  }

  /** Every keystroke while idle puts the pet on the mechanical keycap. */
  noteKeystroke() {
    const now = Date.now();
    this.lastKeyAt = now;
    this.lastAct = now;
    if (this.companion.mode === 'sleep') {
      this.setMode('idle', '!! awake. who did that.');
      return;
    }
    if (this.busy || this.armed) return;
    if (this.companion.mode === 'idle' || this.companion.mode === 'hop') this.setMode('hop');
  }

  beginHold() {
    this.heldFrom = this.companion.mode;
    this.setMode('held', 'ow ow ow');
  }

  endHold() {
    this.lastAct = Date.now();
    this.heldFrom = null;
    this.setMode(this.restingMode(), 'ow. RUDE.');
  }

  switchTo(who) {
    if (who === this.character) return;
    this.busy = false;
    this.lastAct = Date.now();
    this.disarm({ silent: true });
    this.companion.setCharacter(who);
    this.setMode('land', 'incoming…');
  }

  arm(weapon) {
    if (!WEAPONS[weapon]) return;
    this.lastAct = Date.now();
    this.armed = weapon;
    this.onArmedChange(weapon);
    this.resetDisarmTimer();
    if (!this.busy && this.companion.mode !== 'land') {
      this.setMode('scared', WEAPONS[weapon].scare);
    }
  }

  disarm({ silent = false } = {}) {
    clearTimeout(this.disarmTimer);
    this.disarmTimer = null;
    if (!this.armed) return;
    this.armed = null;
    this.onArmedChange(null);
    if (silent) return;
    if (this.companion.mode === 'scared' && !this.busy) {
      this.setMode('idle', "phew… it's gone.");
    } else {
      this.say("phew… it's gone.");
    }
  }

  resetDisarmTimer() {
    clearTimeout(this.disarmTimer);
    this.disarmTimer = setTimeout(() => this.disarm(), DISARM_MS);
  }

  /** Claude started working (hooks, M3). */
  setBusy(mode) {
    this.busy = true;
    this.busyMode = mode;
    this.lastAct = Date.now();
    if (this.companion.mode !== 'held') this.setMode(mode);
  }

  /** Claude stopped working. */
  clearBusy(text) {
    this.busy = false;
    this.lastAct = Date.now();
    if (this.companion.mode !== 'held') this.setMode(this.restingMode(), text);
  }

  // ---------- Claude Code events (M3) ----------

  /**
   * Plays a one-shot animation that outranks the idle behaviours, then falls
   * back to whatever the pet should be doing.
   */
  hold(mode, durationMs, text) {
    this.lastAct = Date.now();
    this.holdUntil = this.lastAct + durationMs;
    this.setMode(mode, text);
  }

  /**
   * Applies one event from the bus. The map is HANDOFF §3a.
   *
   * @param {{event: string, tool?: string, message?: string}} hook
   */
  applyHookEvent(hook) {
    switch (hook.event) {
      // A new session is the companion arriving for work all over again.
      case 'session_start':
        this.busy = false;
        this.holdUntil = 0;
        this.disarm({ silent: true });
        this.setMode('land', 'incoming…');
        break;
      case 'prompt':
        this.setBusy('think');
        break;
      case 'tool_start':
        this.setBusy('work');
        break;
      case 'tool_end':
        this.setBusy('think');
        break;
      case 'done':
        this.celebrate(hook.message);
        break;
      case 'attention':
        this.attention(hook.message);
        break;
      case 'error':
        this.panic(hook.message);
        break;
      default:
        break;
    }
  }

  /**
   * Task finished: a little victory boogie.
   *
   * `dance` is not a sprites.js animation — it is choreographed in companion.js
   * from `irr`'s two neutral sway frames plus a bob, which keeps the frozen
   * sprite library untouched while giving `done` something that reads as
   * celebration rather than as the irritation pose. Confetti follows in M6/M7.
   */
  celebrate(text) {
    this.busy = false;
    this.hold('dance', CELEBRATE_MS, text ?? "I'm done!");
  }

  /**
   * The companion has been hit with an armed weapon.
   *
   * Returns the weapon so the caller can fire off the consequence — typing the
   * prompt, rolling the gun, re-rolling effort. Arming resets its own disarm
   * timer on a strike (HANDOVER §5).
   *
   * @returns {string|null} the weapon that landed
   */
  strike() {
    const weapon = this.armed;
    if (!weapon) return null;
    this.lastAct = Date.now();
    this.resetDisarmTimer();
    const line = WEAPONS[weapon].hit;
    this.hold('freak', STRUCK_MS, line || undefined);
    return weapon;
  }

  /** Claude needs the user: permission prompt, or waiting on input. */
  attention(text) {
    this.holdUntil = 0;
    this.busy = true;
    this.busyMode = 'scared';
    this.lastAct = Date.now();
    this.setMode('scared', text ?? 'hey! it needs you.');
  }

  /** A tool call came back failed. */
  panic(text) {
    this.hold('freak', PANIC_MS, text ?? 'IT BROKE. IT BROKE.');
  }

  // ---------- MCP tool calls (M4) ----------

  /**
   * Applies one MCP tool call. `switch_character` is absent on purpose: it is
   * handled Rust-side so the tray face, the menu checkmark and state.json move
   * together, and it reaches us as an ordinary character event.
   *
   * @param {{tool: string, args: object}} call
   */
  applyMcpCall({ tool, args = {} }) {
    switch (tool) {
      case 'say':
        if (typeof args.text === 'string') {
          const ms = typeof args.seconds === 'number' ? args.seconds * 1000 : BUBBLE_MS;
          this.lastAct = Date.now();
          this.holdUntil = 0;
          this.say(args.text, ms);
        }
        break;
      case 'set_mood':
        this.setMood(args.mood);
        break;
      case 'notify':
        // Native notifications and the alert sound are M6; the bubble and the
        // attention animation are all we can honestly do today.
        this.attention(args.body ?? args.title);
        break;
      case 'celebrate':
        this.celebrate();
        break;
      case 'set_effort':
        if (typeof args.level === 'string') {
          this.say(`⚡ EFFORT LEVEL → ${args.level.toUpperCase()}`);
        }
        break;
      default:
        break;
    }
  }

  /** `set_mood`, including the `celebrate` pseudo-mood. */
  setMood(mood) {
    if (!MCP_MOODS.includes(mood)) return;
    if (mood === 'celebrate') {
      this.celebrate();
      return;
    }
    this.holdUntil = 0;
    this.lastAct = Date.now();
    // Moods Claude sets are sticky: they should not be undone by the next idle
    // timer the way a one-shot would be.
    this.busy = mood !== 'idle';
    this.busyMode = mood;
    this.setMode(mood);
  }

  destroy() {
    clearTimeout(this.disarmTimer);
  }
}

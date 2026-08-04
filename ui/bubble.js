// The speech bubble: a dark pill centred above the companion's head.
// Spec: Design Guide §03 — #3D3929 background, #F5F1EA text, 11px, radius 9,
// padding 4x9, auto-clears after ~2.2-2.6 s.

/** Default dwell for a bubble, in ms (HANDOVER §7). */
export const BUBBLE_MS = 2200;
/** Idle quips linger slightly longer (Design Guide motion table). */
export const QUIP_MS = 2600;

export class Bubble {
  /** @param {HTMLElement} element */
  constructor(element) {
    this.element = element;
    this.text = '';
  }

  get visible() {
    return this.text !== '';
  }

  show(text) {
    this.text = text;
    this.element.textContent = text;
    this.element.classList.add('visible');
  }

  clear() {
    if (!this.visible) return;
    this.text = '';
    this.element.classList.remove('visible');
  }
}

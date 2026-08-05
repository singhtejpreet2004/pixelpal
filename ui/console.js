// The pixel consoles: character select, weapon select, and system info.
//
// A separate window rather than a panel inside the overlay: the character
// console needs far more room than the pet's 240x220 window, and a real window
// can take focus and keyboard input without the overlay giving up its
// click-through behaviour.

import { drawIdle, drawWeapon } from './sprites.js';
import { CHARACTERS, CHARACTER_KEYS, WEAPONS, WEAPON_KEYS } from './characters.js';

const { invoke } = window.__TAURI__.core;

const STAT_MAX = 5;
const PREVIEW_CELL = 1; // 64-cell grid at cell 1 -> a 64px preview
const WEAPON_CELL = 2; // 32-cell grid at cell 2 -> 64px

const titleEl = document.getElementById('title');
const bodyEl = document.getElementById('body');

function statBar(entry) {
  return `${entry.stat} ${'▮'.repeat(entry.lvl)}${'▯'.repeat(STAT_MAX - entry.lvl)}`;
}

function card({ selected, draw, size, name, desc, stat }) {
  const button = document.createElement('button');
  button.className = selected ? 'card selected' : 'card';

  const canvas = document.createElement('canvas');
  canvas.width = size;
  canvas.height = size;
  canvas.style.width = `${size}px`;
  canvas.style.height = `${size}px`;
  draw(canvas.getContext('2d'));
  button.append(canvas);

  // Built node by node rather than via innerHTML: character names and weapon
  // flavour are ours, but a console that renders markup is a console waiting to
  // render someone else's.
  const text = document.createElement('div');
  for (const [className, value] of [['name', name], ['desc', desc], ['stat', stat]]) {
    if (!value) continue;
    const line = document.createElement('div');
    line.className = className;
    line.textContent = value;
    text.append(line);
  }
  button.append(text);

  return button;
}

function renderCharacters(state) {
  titleEl.textContent = 'SELECT CHARACTER';
  for (const key of CHARACTER_KEYS) {
    const entry = CHARACTERS[key];
    const button = card({
      selected: key === state.character,
      size: 64,
      draw: (ctx) => drawIdle(ctx, key, false, PREVIEW_CELL),
      name: entry.name,
      desc: entry.hobbies,
      stat: statBar(entry),
    });
    button.addEventListener('click', () => {
      invoke('choose_character', { who: key }).catch(console.error);
      invoke('close_console').catch(console.error);
    });
    bodyEl.append(button);
  }
}

function renderWeapons(state) {
  titleEl.textContent = 'SELECT WEAPON';
  for (const key of WEAPON_KEYS) {
    const weapon = WEAPONS[key];
    const button = card({
      selected: key === state.armed,
      size: 64,
      draw: (ctx) => drawWeapon(ctx, key, WEAPON_CELL),
      name: weapon.name,
      desc: weapon.flavor,
    });
    button.addEventListener('click', () => {
      invoke('arm_weapon', { weapon: key }).catch(console.error);
      invoke('close_console').catch(console.error);
    });
    bodyEl.append(button);
  }
}

function hooksLabel(state) {
  if (!state.hooks_installed) return 'NOT INSTALLED';
  return state.hooks_stale ? 'STALE — REINSTALL' : 'INSTALLED';
}

function renderInfo(state) {
  titleEl.textContent = 'SYSTEM INFO';
  const entry = CHARACTERS[state.character];
  const rows = [
    ['COMPANION', entry ? entry.name : state.character],
    ['MOOD', state.mood],
    ['ARMED', state.armed ? WEAPONS[state.armed].name : '—'],
    ['EFFORT', state.effort],
    ['POKES', String(state.pokes)],
    ['STRIKES', String(state.strikes)],
    ['UPTIME', state.uptime],
    // A stale shim is the silent failure worth shouting about: the hooks run a
    // copy in ~/.pixelpal/bin, so rebuilding changes nothing until you
    // reinstall them.
    ['HOOKS', hooksLabel(state)],
  ];
  for (const [label, value] of rows) {
    const row = document.createElement('div');
    row.className = 'row';
    const left = document.createElement('span');
    left.textContent = label;
    const right = document.createElement('span');
    right.textContent = value;
    row.append(left, right);
    bodyEl.append(row);
  }
}

async function boot() {
  const state = await invoke('console_state');
  bodyEl.replaceChildren();

  if (state.kind === 'characters') renderCharacters(state);
  else if (state.kind === 'weapons') renderWeapons(state);
  else renderInfo(state);
}

document.getElementById('close').addEventListener('click', () => {
  invoke('close_console').catch(console.error);
});

// Escape closes, and so does losing focus — a console you have to hunt for a
// close button on is a console that outstays its welcome.
document.addEventListener('keydown', (event) => {
  if (event.key === 'Escape') invoke('close_console').catch(console.error);
});
window.addEventListener('blur', () => invoke('close_console').catch(console.error));
document.addEventListener('contextmenu', (event) => event.preventDefault());

// Rust re-shows this window for each console kind, so re-read state on focus.
window.addEventListener('focus', () => boot().catch(console.error));
boot().catch(console.error);

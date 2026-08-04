// Renders the app icon straight out of ui/sprites.js — the same source of truth
// the app renders from — so the icon can never drift from the character art.
//
// Zero dependencies on purpose (sprites.js is dependency-free and stays that
// way): sprites.js only ever touches `ctx.fillStyle` and `ctx.fillRect`, so a
// ~20-line canvas shim plus a hand-rolled PNG encoder is all it takes.
//
// Usage: node scripts/gen-icon.mjs [character]   -> app icon source
//        node scripts/gen-icon.mjs --tray        -> menu-bar face per character
// Then:  pnpm tauri icon src-tauri/icons/source-1024.png

import { deflateSync } from 'node:zlib';
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { drawIdle } from '../ui/sprites.js';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const OUT = resolve(ROOT, 'src-tauri/icons/source-1024.png');
const TRAY_DIR = resolve(ROOT, 'src-tauri/icons/tray');

const SIZE = 1024;
const GRID = 64; // sprites.js authors on a 64x64 cell grid
const CELL = 14; // 64 * 14 = 896, leaving a 64 px margin all round
const OFFSET = (SIZE - GRID * CELL) / 2;

const CHARACTERS = ['suit', 'thot', 'nerd', 'cat', 'dog', 'desi'];

// Mirrors the (unexported) HEADTOP map in sprites.js. Safe to duplicate: the
// sprite library is frozen by contract — "use verbatim, never modify".
const HEAD_TOP = { suit: 12, thot: 8, nerd: 10, cat: 8, dog: 8, desi: 8 };

// A 22x22 cell window around the head, rendered at cell = 2, gives exactly the
// 44x44 physical pixels macOS wants for a 22 pt menu-bar icon — so the face is
// authored pixels at 1:1, never resampled.
const TRAY_CELLS = 22;
const TRAY_CELL = 2;
const TRAY_SIZE = TRAY_CELLS * TRAY_CELL;
const TRAY_LEFT_CELL = 21; // centres the 22-cell window on the 64-cell grid

/** Minimal 2D context: the only two operations sprites.js uses. */
class RgbaCanvas {
  constructor(size) {
    this.size = size;
    this.pixels = new Uint8Array(size * size * 4); // zeroed => transparent
    this.fillStyle = '#000000';
  }

  fillRect(x, y, w, h) {
    const [r, g, b] = parseHex(this.fillStyle);
    const x0 = Math.max(0, Math.round(x));
    const y0 = Math.max(0, Math.round(y));
    const x1 = Math.min(this.size, Math.round(x + w));
    const y1 = Math.min(this.size, Math.round(y + h));
    for (let py = y0; py < y1; py += 1) {
      for (let px = x0; px < x1; px += 1) {
        const i = (py * this.size + px) * 4;
        this.pixels[i] = r;
        this.pixels[i + 1] = g;
        this.pixels[i + 2] = b;
        this.pixels[i + 3] = 255;
      }
    }
  }
}

/** Shifts every draw by a fixed offset so the sprite can be centred. */
function translated(target, dx, dy) {
  return {
    set fillStyle(value) {
      target.fillStyle = value;
    },
    get fillStyle() {
      return target.fillStyle;
    },
    fillRect(x, y, w, h) {
      target.fillRect(x + dx, y + dy, w, h);
    },
  };
}

function parseHex(hex) {
  const value = Number.parseInt(hex.slice(1), 16);
  return [(value >> 16) & 255, (value >> 8) & 255, value & 255];
}

// ---------- PNG encoding ----------

const CRC_TABLE = (() => {
  const table = new Int32Array(256);
  for (let n = 0; n < 256; n += 1) {
    let c = n;
    for (let k = 0; k < 8; k += 1) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    table[n] = c;
  }
  return table;
})();

function crc32(buf) {
  let c = -1;
  for (const byte of buf) c = CRC_TABLE[(c ^ byte) & 0xff] ^ (c >>> 8);
  return (c ^ -1) >>> 0;
}

function chunk(type, data) {
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length);
  const body = Buffer.concat([Buffer.from(type, 'ascii'), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body));
  return Buffer.concat([length, body, crc]);
}

function encodePng(pixels, size) {
  const header = Buffer.alloc(13);
  header.writeUInt32BE(size, 0);
  header.writeUInt32BE(size, 4);
  header[8] = 8; // bit depth
  header[9] = 6; // colour type: RGBA
  // bytes 10-12 stay 0: deflate, adaptive filtering, no interlace

  // One filter byte (0 = None) per scanline; pixel art compresses fine flat.
  const stride = size * 4;
  const raw = Buffer.alloc((stride + 1) * size);
  for (let y = 0; y < size; y += 1) {
    raw[y * (stride + 1)] = 0;
    Buffer.from(pixels.buffer, y * stride, stride).copy(raw, y * (stride + 1) + 1);
  }

  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk('IHDR', header),
    chunk('IDAT', deflateSync(raw, { level: 9 })),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

/** Copies a square region out of a larger canvas. */
function crop(source, sx, sy, size) {
  const out = new Uint8Array(size * size * 4);
  for (let y = 0; y < size; y += 1) {
    const from = ((sy + y) * source.size + sx) * 4;
    out.set(source.pixels.subarray(from, from + size * 4), y * size * 4);
  }
  return out;
}

// ---------- run ----------

function writeAppIcon(character) {
  const canvas = new RgbaCanvas(SIZE);
  drawIdle(translated(canvas, OFFSET, OFFSET), character, false, CELL);
  mkdirSync(dirname(OUT), { recursive: true });
  writeFileSync(OUT, encodePng(canvas.pixels, SIZE));
  console.log(`wrote ${OUT} (${character}, ${SIZE}x${SIZE})`);
}

function writeTrayIcons() {
  mkdirSync(TRAY_DIR, { recursive: true });
  for (const character of CHARACTERS) {
    const full = new RgbaCanvas(GRID * TRAY_CELL);
    drawIdle(full, character, false, TRAY_CELL);
    const face = crop(
      full,
      TRAY_LEFT_CELL * TRAY_CELL,
      (HEAD_TOP[character] - 1) * TRAY_CELL,
      TRAY_SIZE,
    );
    const path = resolve(TRAY_DIR, `${character}.png`);
    writeFileSync(path, encodePng(face, TRAY_SIZE));
    console.log(`wrote ${path} (${TRAY_SIZE}x${TRAY_SIZE})`);
  }
}

if (process.argv[2] === '--tray') writeTrayIcons();
else writeAppIcon(process.argv[2] ?? 'suit');

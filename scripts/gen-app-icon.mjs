// Regenerates the macOS app icon set from the one committed source image.
//
// The source of truth is `src-tauri/icons/source-nerd-1024.png` — a real
// 1024x1024 artwork file committed to the repo, NOT something rendered from
// ui/sprites.js and NOT a path on any one machine. That matters twice over:
//
//   1. The icon a user sees after mounting the .dmg comes from `icon.icns`,
//      which is compiled into PixelPal.app/Contents/Resources at build time.
//      Because the source lives in the repo, every build on every machine
//      produces the same icon. There is no "works on my laptop" failure mode.
//   2. There is deliberately no code path that can regenerate the app icon
//      from the sprite library any more. The old sprite-rendered icon cannot
//      come back by accident. `scripts/gen-icon.mjs` is now tray-only.
//
// `tauri icon` always emits Windows/iOS/Android assets alongside the macOS
// ones and has no platform filter, so this script deletes them afterwards.
// PixelPal is macOS-only; carrying dead assets for three other platforms would
// be noise in the repo and in the bundle.
//
// Usage: pnpm icon

import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync, rmSync, statSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const ICONS_DIR = join(ROOT, 'src-tauri/icons');
const SOURCE = join(ICONS_DIR, 'source-nerd-1024.png');
const TAURI_CLI = join(ROOT, 'node_modules/.bin/tauri');

/** The macOS set referenced by `bundle.icon` in tauri.conf.json, plus siblings
 *  `tauri icon` emits for macOS. Anything else it writes is removed below. */
const KEEP = ['32x32.png', '64x64.png', '128x128.png', '128x128@2x.png', 'icon.icns', 'icon.png'];

/** Non-macOS output of `tauri icon`, deleted on every run to keep this repo
 *  macOS-only. Directories and glob-free names only — no shell expansion. */
const DROP_DIRS = ['android', 'ios'];
const DROP_FILES = [
  'icon.ico',
  'StoreLogo.png',
  'Square30x30Logo.png',
  'Square44x44Logo.png',
  'Square71x71Logo.png',
  'Square89x89Logo.png',
  'Square107x107Logo.png',
  'Square142x142Logo.png',
  'Square150x150Logo.png',
  'Square284x284Logo.png',
  'Square310x310Logo.png',
];

const PNG_MAGIC = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
const EXPECTED_SIZE = 1024;

/**
 * Reads width, height, bit depth and colour type out of a PNG's IHDR chunk.
 * IHDR is required by the spec to be the first chunk, so its fields sit at
 * fixed offsets — no decoder or dependency needed.
 */
function readPngHeader(path) {
  const buf = readFileSync(path);
  if (!buf.subarray(0, 8).equals(PNG_MAGIC)) {
    throw new Error(`${path} is not a PNG file`);
  }
  return {
    width: buf.readUInt32BE(16),
    height: buf.readUInt32BE(20),
    bitDepth: buf[24],
    colorType: buf[25],
  };
}

/** Fails loudly before invoking the CLI, so a bad source never half-generates. */
function validateSource() {
  if (!existsSync(SOURCE)) {
    throw new Error(
      `missing icon source ${SOURCE}\n` +
        'This file is committed to the repo on purpose — restore it from git rather than ' +
        'pointing this script at a file outside the repository.',
    );
  }
  const { width, height, colorType } = readPngHeader(SOURCE);
  if (width !== EXPECTED_SIZE || height !== EXPECTED_SIZE) {
    throw new Error(`icon source must be ${EXPECTED_SIZE}x${EXPECTED_SIZE}, got ${width}x${height}`);
  }
  if (colorType !== 6) {
    throw new Error(`icon source must be RGBA (PNG colour type 6), got colour type ${colorType}`);
  }
}

function generate() {
  if (!existsSync(TAURI_CLI)) {
    throw new Error(`missing ${TAURI_CLI} — run \`pnpm install\` first`);
  }
  const result = spawnSync(TAURI_CLI, ['icon', SOURCE], { cwd: ROOT, stdio: 'inherit' });
  if (result.error) throw result.error;
  if (result.status !== 0) {
    throw new Error(`tauri icon exited with status ${result.status}`);
  }
}

function pruneNonMacOs() {
  for (const name of DROP_DIRS) {
    rmSync(join(ICONS_DIR, name), { recursive: true, force: true });
  }
  for (const name of DROP_FILES) {
    rmSync(join(ICONS_DIR, name), { force: true });
  }
}

/** Guarantees the run actually produced every file the bundle config needs. */
function verify() {
  for (const name of KEEP) {
    const path = join(ICONS_DIR, name);
    if (!existsSync(path)) throw new Error(`tauri icon did not produce ${name}`);
    if (statSync(path).size === 0) throw new Error(`${name} is empty`);
  }
  console.log(`app icon regenerated from ${SOURCE}:`);
  for (const name of KEEP) {
    console.log(`  ${name} (${statSync(join(ICONS_DIR, name)).size} bytes)`);
  }
}

validateSource();
generate();
pruneNonMacOs();
verify();

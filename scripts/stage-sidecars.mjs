// Stages the two `cli/` binaries where `tauri build` expects to find sidecars.
//
// Why this exists: PixelPal is not one binary. The hook shim (`pixelpal-emit`)
// and the MCP server (`pixelpal-mcp`) have to travel *inside* the .app, because
// onboarding installs copies of them from next to the running executable. A
// bundle without them looks fine and then fails quest 1 with "could not find
// pixelpal-emit next to PixelPal" on somebody else's machine.
//
// Tauri's sidecar mechanism wants each binary suffixed with the Rust target
// triple, and strips that suffix when it bundles. So this builds the workspace
// in release and copies the results to `src-tauri/binaries/<name>-<triple>`.
//
// Zero dependencies, same as the other generators here.

import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync, chmodSync, existsSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const OUT_DIR = join(ROOT, 'src-tauri', 'binaries');
const SIDECARS = ['pixelpal-emit', 'pixelpal-mcp'];
/** Sidecars must be executable inside the bundle. */
const EXECUTABLE = 0o755;

/** The triple Tauri will look for, straight from the toolchain. */
function hostTriple() {
  const out = execFileSync('rustc', ['-vV'], { encoding: 'utf8' });
  const line = out.split('\n').find((l) => l.startsWith('host:'));
  if (!line) throw new Error('could not read the host target triple from rustc -vV');
  return line.slice('host:'.length).trim();
}

function main() {
  const triple = hostTriple();
  console.log(`[sidecars] target ${triple}`);

  // Only the two CLI crates, deliberately — NOT `--workspace`.
  //
  // `tauri-build` validates that every declared sidecar exists while it
  // compiles the app, so building the app in the same pass would fail with
  // "resource path binaries/pixelpal-emit-… doesn't exist" before this script
  // ever got to stage them. The app is built afterwards, by `tauri build`.
  console.log(`[sidecars] cargo build --release ${SIDECARS.map((s) => `-p ${s}`).join(' ')}`);
  execFileSync('cargo', ['build', '--release', ...SIDECARS.flatMap((s) => ['-p', s])], {
    cwd: ROOT,
    stdio: 'inherit',
  });

  mkdirSync(OUT_DIR, { recursive: true });
  for (const name of SIDECARS) {
    const from = join(ROOT, 'target', 'release', name);
    if (!existsSync(from)) {
      throw new Error(`missing ${from} — did the workspace build succeed?`);
    }
    const to = join(OUT_DIR, `${name}-${triple}`);
    copyFileSync(from, to);
    chmodSync(to, EXECUTABLE);
    console.log(`[sidecars] staged ${name}`);
  }
}

main();

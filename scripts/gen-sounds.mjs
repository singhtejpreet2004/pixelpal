// Generates every retro SFX in `ui/sfx/` from the presets below — no
// dependencies, no downloaded assets, no license questions (HANDOFF §5).
//
//   node scripts/gen-sounds.mjs
//
// The synthesiser is the sfxr/jsfxr algorithm (DrPetter's sfxr, MIT/public
// domain), reimplemented here so the repo can regenerate its own audio. Every
// preset below is the whole recipe: same params + same `seed` produce a
// byte-identical .wav, which is why the committed files can be trusted and
// re-derived. `sounds/GENERATE.md` documents what each one is for.

import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const OUT_DIR = join(dirname(fileURLToPath(import.meta.url)), '..', 'ui', 'sfx');
const SAMPLE_RATE = 44100;
const BITS_PER_SAMPLE = 16;
/** sfxr's own output headroom; presets are mixed relative to this. */
const MASTER_VOLUME = 0.05;
/** Waveforms, in sfxr's order. */
const SQUARE = 0;
const SAW = 1;
const SINE = 2;
const NOISE = 3;

/** Default parameter set — a preset only lists what it changes. */
const DEFAULTS = {
  waveType: SQUARE,
  seed: 1,
  attack: 0.0,
  sustain: 0.3,
  punch: 0.0,
  decay: 0.4,
  baseFreq: 0.3,
  freqLimit: 0.0,
  freqRamp: 0.0,
  freqDramp: 0.0,
  vibStrength: 0.0,
  vibSpeed: 0.0,
  arpMod: 0.0,
  arpSpeed: 0.0,
  duty: 0.0,
  dutyRamp: 0.0,
  repeatSpeed: 0.0,
  phaOffset: 0.0,
  phaRamp: 0.0,
  lpfFreq: 1.0,
  lpfRamp: 0.0,
  lpfResonance: 0.0,
  hpfFreq: 0.0,
  hpfRamp: 0.0,
  volume: 0.5,
};

/**
 * The nine one-shots the companion plays. Keep this table and
 * `sounds/GENERATE.md` in sync — the doc is the human-readable half.
 */
const PRESETS = {
  // Parachute landing: a soft low thump with a fast pitch drop.
  'land-thud': {
    waveType: NOISE,
    seed: 0x1a5d,
    baseFreq: 0.24,
    freqRamp: -0.34,
    attack: 0.0,
    sustain: 0.09,
    punch: 0.42,
    decay: 0.28,
    lpfFreq: 0.28,
    volume: 0.62,
  },
  // The lightbulb / "Claude needs you" ding: a two-note pickup chime.
  'bulb-ding': {
    waveType: SINE,
    seed: 0x2c11,
    baseFreq: 0.52,
    attack: 0.0,
    sustain: 0.07,
    punch: 0.5,
    decay: 0.34,
    arpMod: 0.42,
    arpSpeed: 0.62,
    volume: 0.45,
  },
  // One keycap clack. sfx.js retriggers it to build the work/freak clatter,
  // which reads better than a seamed loop and jitters like real typing.
  'keyboard-clatter': {
    waveType: NOISE,
    seed: 0x3f07,
    baseFreq: 0.62,
    freqRamp: -0.22,
    attack: 0.0,
    sustain: 0.016,
    punch: 0.3,
    decay: 0.085,
    hpfFreq: 0.22,
    lpfFreq: 0.7,
    volume: 0.34,
  },
  // THE WHIP: an upward hiss that snaps off.
  'whip-crack': {
    waveType: NOISE,
    seed: 0x4b2e,
    baseFreq: 0.42,
    freqRamp: 0.38,
    attack: 0.02,
    sustain: 0.05,
    punch: 0.6,
    decay: 0.14,
    hpfFreq: 0.15,
    volume: 0.6,
  },
  // THE BAT: a dull wooden bonk.
  'bat-bonk': {
    waveType: SQUARE,
    seed: 0x5d80,
    baseFreq: 0.19,
    freqRamp: -0.42,
    attack: 0.0,
    sustain: 0.06,
    punch: 0.5,
    decay: 0.2,
    duty: 0.42,
    lpfFreq: 0.34,
    volume: 0.58,
  },
  // THE SLIPPER: a flat, immediate slap.
  'slipper-slap': {
    waveType: NOISE,
    seed: 0x6e33,
    baseFreq: 0.55,
    freqRamp: -0.5,
    attack: 0.0,
    sustain: 0.03,
    punch: 0.55,
    decay: 0.1,
    hpfFreq: 0.1,
    volume: 0.6,
  },
  // Sleeping: one slow snore, wobbly on purpose.
  snore: {
    waveType: SAW,
    seed: 0x7a91,
    baseFreq: 0.11,
    freqRamp: 0.06,
    freqDramp: -0.14,
    attack: 0.3,
    sustain: 0.34,
    decay: 0.44,
    vibStrength: 0.42,
    vibSpeed: 0.24,
    lpfFreq: 0.22,
    volume: 0.3,
  },
  // Idle mutter: the little blip under a quip bubble.
  'quip-blip': {
    waveType: SQUARE,
    seed: 0x8c40,
    baseFreq: 0.44,
    freqRamp: 0.12,
    attack: 0.0,
    sustain: 0.035,
    punch: 0.2,
    decay: 0.07,
    duty: 0.3,
    volume: 0.28,
  },
  // Task done: a rising four-step fanfare (arpeggio + repeat).
  'confetti-fanfare': {
    waveType: SQUARE,
    seed: 0x9e6b,
    baseFreq: 0.34,
    attack: 0.0,
    sustain: 0.09,
    punch: 0.4,
    decay: 0.42,
    arpMod: 0.55,
    arpSpeed: 0.5,
    repeatSpeed: 0.62,
    duty: 0.25,
    volume: 0.5,
  },
  // Falling asleep: a single soft "Zzz" sigh.
  zzz: {
    waveType: SINE,
    seed: 0xa2f8,
    baseFreq: 0.3,
    freqRamp: -0.18,
    attack: 0.16,
    sustain: 0.12,
    decay: 0.4,
    vibStrength: 0.3,
    vibSpeed: 0.32,
    volume: 0.26,
  },
};

/**
 * Deterministic PRNG (mulberry32) so a preset's noise is reproducible. sfxr
 * uses the platform RNG here; a seeded one is what makes the committed .wav
 * files verifiable.
 *
 * @param {number} seed
 * @returns {() => number} uniform in [0, 1)
 */
function mulberry32(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/**
 * Renders one preset to mono float samples in [-1, 1], following sfxr's
 * generator: envelope * (oscillator -> low-pass -> high-pass -> phaser),
 * 8x supersampled.
 *
 * @param {typeof DEFAULTS} params
 * @returns {Float32Array}
 */
function synthesise(params) {
  const p = { ...DEFAULTS, ...params };
  const random = mulberry32(p.seed);

  let fperiod = 100 / (p.baseFreq * p.baseFreq + 0.001);
  let period = Math.trunc(fperiod);
  const maxPeriod = 100 / (p.freqLimit * p.freqLimit + 0.001);
  let fslide = 1 - p.freqRamp ** 3 * 0.01;
  const fdslide = -(p.freqDramp ** 3) * 0.000001;

  let squareDuty = 0.5 - p.duty * 0.5;
  const squareSlide = -p.dutyRamp * 0.00005;

  const arpMod = p.arpMod >= 0 ? 1 - p.arpMod ** 2 * 0.9 : 1 + p.arpMod ** 2 * 10;
  let arpTime = 0;
  let arpLimit = p.arpSpeed === 1 ? 0 : Math.trunc((1 - p.arpSpeed) ** 2 * 20000 + 32);

  let fltp = 0;
  let fltdp = 0;
  let fltphp = 0;
  let fltw = p.lpfFreq ** 3 * 0.1;
  const fltwD = 1 + p.lpfRamp * 0.0001;
  let fltdmp = (5 / (1 + p.lpfResonance ** 2 * 20)) * (0.01 + fltw);
  if (fltdmp > 0.8) fltdmp = 0.8;
  let flthp = p.hpfFreq ** 2 * 0.1;
  const flthpD = 1 + p.hpfRamp * 0.0003;

  let vibPhase = 0;
  const vibSpeed = p.vibSpeed ** 2 * 0.01;
  const vibAmp = p.vibStrength * 0.5;

  const envLength = [
    Math.trunc(p.attack ** 2 * 100000),
    Math.trunc(p.sustain ** 2 * 100000),
    Math.trunc(p.decay ** 2 * 100000),
  ];
  let envStage = 0;
  let envTime = 0;

  let fphase = p.phaOffset ** 2 * 1020 * Math.sign(p.phaOffset || 1);
  let fdphase = p.phaRamp ** 2 * Math.sign(p.phaRamp || 1);
  let iphase = Math.min(1023, Math.abs(Math.trunc(fphase)));
  let ipp = 0;
  const phaserBuffer = new Float32Array(1024);

  const noiseBuffer = new Float32Array(32);
  for (let i = 0; i < 32; i += 1) noiseBuffer[i] = random() * 2 - 1;

  let repTime = 0;
  const repLimit = p.repeatSpeed === 0 ? 0 : Math.trunc((1 - p.repeatSpeed) ** 2 * 20000 + 32);

  let phase = 0;
  const gain = 2 * p.volume;
  const out = [];

  for (;;) {
    repTime += 1;
    if (repLimit !== 0 && repTime >= repLimit) {
      repTime = 0;
      fperiod = 100 / (p.baseFreq * p.baseFreq + 0.001);
      fslide = 1 - p.freqRamp ** 3 * 0.01;
      arpTime = 0;
      arpLimit = p.arpSpeed === 1 ? 0 : Math.trunc((1 - p.arpSpeed) ** 2 * 20000 + 32);
    }

    arpTime += 1;
    if (arpLimit !== 0 && arpTime >= arpLimit) {
      arpLimit = 0;
      fperiod *= arpMod;
    }

    fslide += fdslide;
    fperiod *= fslide;
    if (fperiod > maxPeriod) {
      fperiod = maxPeriod;
      if (p.freqLimit > 0) break;
    }

    let rfperiod = fperiod;
    if (vibAmp > 0) {
      vibPhase += vibSpeed;
      rfperiod = fperiod * (1 + Math.sin(vibPhase) * vibAmp);
    }
    period = Math.max(8, Math.trunc(rfperiod));

    squareDuty = Math.min(0.5, Math.max(0, squareDuty + squareSlide));

    envTime += 1;
    while (envTime > envLength[envStage]) {
      envTime = 0;
      envStage += 1;
      if (envStage === 3) break;
    }
    if (envStage === 3) break;

    let envVol;
    if (envStage === 0) {
      envVol = envLength[0] === 0 ? 1 : envTime / envLength[0];
    } else if (envStage === 1) {
      const t = envLength[1] === 0 ? 1 : envTime / envLength[1];
      envVol = 1 + (1 - t) * 2 * p.punch;
    } else {
      envVol = envLength[2] === 0 ? 0 : 1 - envTime / envLength[2];
    }

    fphase += fdphase;
    iphase = Math.min(1023, Math.abs(Math.trunc(fphase)));

    if (flthpD !== 0) {
      flthp = Math.min(0.1, Math.max(0.00001, flthp * flthpD));
    }

    let sample = 0;
    for (let si = 0; si < 8; si += 1) {
      phase += 1;
      if (phase >= period) {
        phase %= period;
        if (p.waveType === NOISE) {
          for (let i = 0; i < 32; i += 1) noiseBuffer[i] = random() * 2 - 1;
        }
      }

      const fp = phase / period;
      let sub;
      if (p.waveType === SQUARE) sub = fp < squareDuty ? 0.5 : -0.5;
      else if (p.waveType === SAW) sub = 1 - fp * 2;
      else if (p.waveType === SINE) sub = Math.sin(fp * 2 * Math.PI);
      else sub = noiseBuffer[Math.trunc((phase * 32) / period) & 31];

      const pp = fltp;
      fltw = Math.min(0.1, Math.max(0, fltw * fltwD));
      if (p.lpfFreq !== 1) {
        fltdp += (sub - fltp) * fltw;
        fltdp -= fltdp * fltdmp;
      } else {
        fltp = sub;
        fltdp = 0;
      }
      fltp += fltdp;

      fltphp += fltp - pp;
      fltphp -= fltphp * flthp;
      sub = fltphp;

      phaserBuffer[ipp & 1023] = sub;
      sub += phaserBuffer[(ipp - iphase + 1024) & 1023];
      ipp = (ipp + 1) & 1023;

      sample += sub;
    }

    sample = (sample / 8) * MASTER_VOLUME * envVol * gain;
    out.push(Math.min(1, Math.max(-1, sample)));
  }

  return Float32Array.from(out);
}

/**
 * Wraps mono float samples in a 16-bit PCM RIFF container.
 *
 * @param {Float32Array} samples
 * @returns {Buffer}
 */
function toWav(samples) {
  const byteRate = (SAMPLE_RATE * BITS_PER_SAMPLE) / 8;
  const dataBytes = samples.length * 2;
  const buffer = Buffer.alloc(44 + dataBytes);

  buffer.write('RIFF', 0, 'ascii');
  buffer.writeUInt32LE(36 + dataBytes, 4);
  buffer.write('WAVE', 8, 'ascii');
  buffer.write('fmt ', 12, 'ascii');
  buffer.writeUInt32LE(16, 16); // PCM chunk size
  buffer.writeUInt16LE(1, 20); // format: PCM
  buffer.writeUInt16LE(1, 22); // channels: mono
  buffer.writeUInt32LE(SAMPLE_RATE, 24);
  buffer.writeUInt32LE(byteRate, 28);
  buffer.writeUInt16LE(2, 32); // block align
  buffer.writeUInt16LE(BITS_PER_SAMPLE, 34);
  buffer.write('data', 36, 'ascii');
  buffer.writeUInt32LE(dataBytes, 40);

  for (let i = 0; i < samples.length; i += 1) {
    buffer.writeInt16LE(Math.round(samples[i] * 32767), 44 + i * 2);
  }
  return buffer;
}

mkdirSync(OUT_DIR, { recursive: true });
for (const [name, preset] of Object.entries(PRESETS)) {
  const samples = synthesise(preset);
  const wav = toWav(samples);
  writeFileSync(join(OUT_DIR, `${name}.wav`), wav);
  const ms = Math.round((samples.length / SAMPLE_RATE) * 1000);
  console.log(`ui/sfx/${name}.wav — ${ms} ms, ${wav.length} bytes`);
}

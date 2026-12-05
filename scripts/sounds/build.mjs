// Original synthesized sound effects, written as WAV and encoded to OGG Opus + MP3.
//   npm run gen:sounds
// The tones are dedicated to the public domain under CC0. See public/sounds/LICENSE.md.

import { spawnSync } from "node:child_process";
import { mkdirSync, writeFileSync, rmSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "../..");
const outDir = join(root, "public/sounds");
const rate = 22050;

function clamp(v) {
  return Math.max(-1, Math.min(1, v));
}

function envAdsr(t, dur, a = 0.01, d = 0.08, s = 0.55) {
  if (t < 0 || t > dur) return 0;
  if (t < a) return t / a;
  const rel = dur * 0.35;
  if (t > dur - rel) return s * Math.max(0, (dur - t) / rel);
  if (t < a + d) return 1 - ((t - a) / d) * (1 - s);
  return s;
}

function sine(freq, t) {
  return Math.sin(2 * Math.PI * freq * t);
}

function render(seconds, fn) {
  const n = Math.floor(rate * seconds);
  const samples = new Int16Array(n);
  for (let i = 0; i < n; i++) {
    const t = i / rate;
    samples[i] = Math.round(clamp(fn(t)) * 32767);
  }
  return samples;
}

function wavBytes(samples) {
  const dataSize = samples.length * 2;
  const buf = Buffer.alloc(44 + dataSize);
  buf.write("RIFF", 0);
  buf.writeUInt32LE(36 + dataSize, 4);
  buf.write("WAVE", 8);
  buf.write("fmt ", 12);
  buf.writeUInt32LE(16, 16);
  buf.writeUInt16LE(1, 20);
  buf.writeUInt16LE(1, 22);
  buf.writeUInt32LE(rate, 24);
  buf.writeUInt32LE(rate * 2, 28);
  buf.writeUInt16LE(2, 32);
  buf.writeUInt16LE(16, 34);
  buf.write("data", 36);
  buf.writeUInt32LE(dataSize, 40);
  for (let i = 0; i < samples.length; i++) buf.writeInt16LE(samples[i], 44 + i * 2);
  return buf;
}

function note(freq, start, dur, vol, t, partials = [1, 0.35, 0.12]) {
  const local = t - start;
  const e = envAdsr(local, dur, 0.012, dur * 0.25, 0.4);
  let s = 0;
  partials.forEach((amp, i) => {
    s += amp * sine(freq * (i + 1), local);
  });
  return s * e * vol;
}

const clips = {
  chime: render(0.8, (t) =>
    note(523.25, 0, 0.55, 0.28, t) + note(659.25, 0.16, 0.5, 0.26, t) + note(783.99, 0.32, 0.48, 0.24, t)),
  "warn-1min": render(1.2, (t) =>
    note(698.46, 0.02, 0.5, 0.32, t) + note(880, 0.28, 0.7, 0.3, t, [1, 0.2, 0.08])),
  tick: render(0.1, (t) => {
    const e = Math.exp(-t * 45);
    return (sine(1400, t) * 0.45 + sine(700, t) * 0.2) * e;
  }),
  goodbye: render(1.5, (t) =>
    note(659.25, 0, 0.45, 0.22, t) +
    note(523.25, 0.22, 0.45, 0.22, t) +
    note(440, 0.44, 0.5, 0.2, t) +
    note(349.23, 0.7, 0.7, 0.22, t) +
    note(1567.98, 0.15, 0.9, 0.06, t, [1, 0.2])),
  "todo-ding": render(0.5, (t) => note(1567.98, 0, 0.45, 0.34, t, [1, 0.25, 0.08]) + note(2093, 0.02, 0.3, 0.08, t, [1])),
  done: render(0.4, (t) => note(880, 0, 0.18, 0.28, t) + note(1174.66, 0.12, 0.26, 0.26, t)),
  "pet-click": render(0.2, (t) => {
    const e = Math.exp(-t * 28);
    return sine(520 * Math.exp(-t * 6), t) * 0.4 * e + sine(980, t) * 0.08 * e;
  }),
  "pet-hello": render(0.6, (t) => note(740, 0.02, 0.22, 0.3, t) + note(988, 0.18, 0.32, 0.28, t)),
  "pet-yawn": render(1.2, (t) => {
    const e = envAdsr(t, 1.15, 0.18, 0.4, 0.5);
    const noise = Math.sin(t * 90) * Math.sin(t * 37) * 0.25;
    const tone = sine(220 - t * 80, t) * 0.35 + sine(140 - t * 30, t) * 0.2;
    return (noise + tone) * e * 0.7;
  }),
  relief: render(0.6, (t) => {
    const e = envAdsr(t, 0.55, 0.05, 0.2, 0.4) * (1 - t / 0.6);
    return (sine(300 - t * 120, t) * 0.25 + Math.sin(t * 50) * Math.sin(t * 17) * 0.15) * e;
  }),
  drop: render(0.2, (t) => {
    const e = Math.exp(-t * 22);
    return (sine(150, t) * 0.5 + sine(90, t) * 0.35) * e;
  }),
  error: render(0.6, (t) => note(311.13, 0, 0.28, 0.32, t, [1, 0.15]) + note(233.08, 0.22, 0.34, 0.3, t, [1, 0.15])),
};

const hellos = {
  kitten: 1.18,
  fox: 1,
  penguin: 0.82,
  cloud: 1.08,
};

function hello(shift) {
  return render(0.6, (t) => note(740 * shift, 0.02, 0.22, 0.3, t) + note(988 * shift, 0.18, 0.32, 0.28, t));
}

function encode(samples, destBase) {
  const wav = join("/tmp", `${destBase.split("/").pop()}.wav`);
  writeFileSync(wav, wavBytes(samples));
  const ogg = spawnSync("ffmpeg", ["-y", "-loglevel", "error", "-i", wav, "-c:a", "libopus", "-b:a", "48k", "-application", "audio", `${destBase}.ogg`], { encoding: "utf8" });
  const mp3 = spawnSync("ffmpeg", ["-y", "-loglevel", "error", "-i", wav, "-c:a", "libmp3lame", "-q:a", "6", `${destBase}.mp3`], { encoding: "utf8" });
  rmSync(wav, { force: true });
  if (ogg.status !== 0 || mp3.status !== 0) {
    console.error(ogg.stderr || mp3.stderr);
    process.exit(1);
  }
}

mkdirSync(outDir, { recursive: true });
for (const [name, samples] of Object.entries(clips)) {
  encode(samples, join(outDir, name));
  process.stdout.write(`${name} `);
}
console.log("");
for (const [id, shift] of Object.entries(hellos)) {
  const dir = join(root, "public/skins", id, "sounds");
  mkdirSync(dir, { recursive: true });
  encode(hello(shift), join(dir, "hello"));
  process.stdout.write(`${id} `);
}
console.log("\nsounds written");

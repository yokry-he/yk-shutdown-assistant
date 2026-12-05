// Pose timelines for the 16 design-doc states (115 frames per skin).
// Arm angles: 0 points down, positive rotates clockwise (SVG y grows downward).
// About 120–160 lifts a paw up. Cloud idle eyes stay nearly closed, matching the concept.

export const STATES = [
  { id: "idle", frames: 8, fps: 6, loop: true },
  { id: "blink", frames: 4, fps: 12, loop: false },
  { id: "groom", frames: 10, fps: 8, loop: false },
  { id: "walk", frames: 8, fps: 10, loop: true },
  { id: "happy", frames: 6, fps: 12, loop: false },
  { id: "talk", frames: 4, fps: 8, loop: true },
  { id: "alert", frames: 6, fps: 10, loop: true },
  { id: "sign", frames: 10, fps: 10, loop: [6, 9] },
  { id: "yawn", frames: 10, fps: 8, loop: false },
  { id: "sleepy", frames: 8, fps: 4, loop: true },
  { id: "sleeping", frames: 6, fps: 4, loop: true },
  { id: "wave", frames: 12, fps: 10, loop: false },
  { id: "relief", frames: 8, fps: 10, loop: false },
  { id: "drag", frames: 4, fps: 12, loop: true },
  { id: "drop", frames: 5, fps: 14, loop: false },
  { id: "peek", frames: 6, fps: 10, loop: false },
];

export const FRAME_COUNT = STATES.reduce((sum, state) => sum + state.frames, 0);

const CLOUD = "cloud";

function wave(i, n) {
  return Math.sin((i / n) * Math.PI * 2);
}

function base(species) {
  if (species === CLOUD) return { eye: 0.12, mouth: "smile", mouthOpen: 0.15 };
  return { eye: 1, mouth: "smile", mouthOpen: 0.2 };
}

export function poseAt(id, i, n, species) {
  const cloud = species === CLOUD;
  const t = n <= 1 ? 0 : i / (n - 1);
  const w = wave(i, n);
  const b = base(species);
  const openEye = cloud ? 0.95 : 1;

  switch (id) {
    case "idle":
      return { ...b, y: w * 1.6, sy: 1 + w * 0.012, tail: w * 4, ear: w * 2 };
    case "blink": {
      const eyes = cloud ? [0.12, 0.02, 0, 0.1] : [1, 0.2, 0.02, 0.75];
      return { ...b, eye: eyes[i] ?? b.eye, y: Math.sin((i / n) * Math.PI) * 0.6, tail: w * 3 };
    }
    case "groom": {
      const up = Math.sin(t * Math.PI);
      return {
        ...b,
        headRot: species === "fox" ? 10 * up : -12 * up,
        armL: species === "fox" ? 30 : 55 + 60 * up,
        armR: species === "fox" ? 55 + 90 * up : 30,
        mouth: up > 0.45 && species !== "penguin" ? "open" : "smile",
        mouthOpen: up * 0.6,
        eye: cloud ? 0.1 : 0.72,
        y: -up,
        tail: up * 6,
      };
    }
    case "walk": {
      const bob = Math.abs(w);
      return {
        ...b,
        y: -bob * 3.2,
        rot: w * (species === "penguin" ? 7 : 4.5),
        x: cloud ? w * 7 : w * 1.5,
        leg: w,
        tail: w * 14,
        ear: w * 3,
        sy: 1 + bob * 0.02,
      };
    }
    case "happy": {
      const hop = Math.sin(t * Math.PI);
      return {
        ...b,
        eye: openEye,
        y: -12 * hop,
        sy: 1 - hop * 0.05,
        sx: 1 + hop * 0.04,
        mouth: "happy",
        mouthOpen: 0.8,
        spark: hop,
        tail: hop * 10,
        armL: 150 * hop,
        armR: 210 * hop,
      };
    }
    case "talk": {
      const opens = [0.25, 0.95, 0.4, 1];
      return { ...b, eye: cloud ? 0.55 : 1, mouth: "talk", mouthOpen: opens[i] ?? 0.5, y: w * 1 };
    }
    case "alert":
      return {
        ...b,
        eye: openEye + 0.08,
        y: -2 + w * 0.8,
        rot: Math.sin(i * 1.7) * 2.2,
        mouth: "o",
        mouthOpen: 0.7,
        pupil: Math.sin(i * 1.4) * 1.2,
        ear: -4,
        tail: w * 6,
      };
    case "sign": {
      const raised = i < 6 ? i / 5 : 1;
      const bob = i >= 6 ? Math.sin(((i - 6) / 4) * Math.PI * 2) * 1.4 : 0;
      return {
        ...b,
        sign: raised,
        y: bob,
        armL: 35 + 130 * raised,
        armR: 35 + 160 * raised,
        mouth: "smile",
        eye: cloud ? 0.35 : 1,
      };
    }
    case "yawn": {
      const a = Math.sin(t * Math.PI);
      return {
        ...b,
        eye: cloud ? 0.04 : Math.max(0.02, 1 - a * 0.98),
        mouth: "yawn",
        mouthOpen: a,
        headRot: 8 * a,
        armL: 40 + 90 * a,
        y: a * 2,
        tail: -a * 4,
      };
    }
    case "sleepy":
      return {
        ...b,
        eye: cloud ? 0.04 : 0.32,
        headRot: 9,
        y: 3 + w * 1.1,
        mouth: "flat",
        zzz: 0.45,
        tail: w * 2,
        sy: 0.985,
      };
    case "sleeping":
      return {
        ...b,
        eye: 0.02,
        headRot: 12,
        y: 5 + w * 0.8,
        mouth: "flat",
        zzz: 0.65 + (i % n) / n * 0.35,
        tail: 0,
        sy: 0.97,
      };
    case "wave": {
      const swing = Math.sin((i / 12) * Math.PI * 4);
      return {
        ...b,
        eye: openEye,
        mouth: "happy",
        mouthOpen: 0.55,
        armR: 125 + swing * 22,
        y: w * 1,
        tail: swing * 6,
        ear: swing * 2,
      };
    }
    case "relief": {
      const a = Math.sin(t * Math.PI);
      return {
        ...b,
        sy: 1 - a * 0.07,
        y: a * 4,
        eye: cloud ? 0.08 + (1 - a) * 0.15 : 0.35 + (1 - a) * 0.65,
        mouth: "smile",
        mouthOpen: 0.15 + a * 0.2,
        headRot: a * 4,
      };
    }
    case "drag":
      return {
        ...b,
        y: -8,
        rot: w * 7,
        drag: 1,
        eye: openEye,
        mouth: "o",
        mouthOpen: 0.85,
        armL: -28 + w * 6,
        armR: 32 + w * 6,
        leg: 0.35,
        sy: 1.05,
        sx: 0.96,
        tail: 18 + w * 8,
        ear: -6,
      };
    case "drop": {
      const ys = [-24, -8, 7, -4, 0];
      const sys = [1.02, 1, 0.84, 1.06, 1];
      const sxs = [0.98, 1, 1.1, 0.97, 1];
      return {
        ...b,
        y: ys[i] ?? 0,
        sy: sys[i] ?? 1,
        sx: sxs[i] ?? 1,
        eye: i < 2 ? openEye : b.eye,
        mouth: i < 3 ? "o" : "smile",
        mouthOpen: i < 3 ? 0.5 : 0.2,
        drag: i === 0 ? 0.4 : 0,
      };
    }
    case "peek": {
      const peeks = [58, 42, 26, 14, 5, 0];
      return {
        ...b,
        peek: peeks[i] ?? 0,
        eye: openEye,
        pupil: -0.8,
        mouth: "smile",
        y: 0,
      };
    }
    default:
      return b;
  }
}

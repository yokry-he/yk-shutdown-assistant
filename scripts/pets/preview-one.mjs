import { writeFileSync, mkdirSync } from "node:fs";
import { Resvg } from "@resvg/resvg-js";
import { frameSvg } from "./draw.mjs";
import { poseAt } from "./poses.mjs";

const out = "/tmp/pet-preview";
mkdirSync(out, { recursive: true });
const species = process.argv[2] ?? "kitten";
const state = process.argv[3] ?? "idle";
const frame = Number(process.argv[4] ?? 0);
const counts = { idle: 8, blink: 4, groom: 10, walk: 8, happy: 6, talk: 4, alert: 6, sign: 10, yawn: 10, sleepy: 8, sleeping: 6, wave: 12, relief: 8, drag: 4, drop: 5, peek: 6 };
const svg = frameSvg(species, poseAt(state, frame, counts[state], species));
const png = new Resvg(svg, { fitTo: { mode: "width", value: 384 } }).render().asPng();
const file = `${out}/${species}-${state}-${frame}.png`;
writeFileSync(file, png);
console.log(file);

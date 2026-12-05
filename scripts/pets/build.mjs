// Rebuild every skin from the SVG rig:
//   npm run gen:pets
// Writes public/skins/<id>/*.png + pack.json + lines, and docs/screenshots/pets/.

import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { Resvg } from "@resvg/resvg-js";
import { PNG } from "pngjs";
import { GIFEncoder, quantize, applyPalette } from "gifenc/dist/gifenc.esm.js";
import { frameSvg } from "./draw.mjs";
import { FRAME_COUNT, STATES, poseAt } from "./poses.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "../..");
const PX = 384;
const HALF = 192;

const CHARACTERS = [
  { id: "kitten", name: "晚晚", nameEn: "Wanwan", click: ["喵？要做什么呢", "我在～"], clickEn: ["Mrow? What do you need?", "I'm here."] },
  { id: "fox", name: "小狐狸", nameEn: "the little fox", click: ["嗯？要做什么呢", "我在～"], clickEn: ["Hmm? What do you need?", "I'm here."] },
  { id: "penguin", name: "小企鹅", nameEn: "the little penguin", click: ["咕？要做什么呢", "我在～"], clickEn: ["Gwuk? What do you need?", "I'm here."] },
  { id: "cloud", name: "困困云", nameEn: "the sleepy cloud", click: ["嗯……要做什么呢", "我在这儿呀"], clickEn: ["Mmm... what do you need?", "I'm right here."] },
];

function raster(svg, width) {
  return PNG.sync.read(new Resvg(svg, { fitTo: { mode: "width", value: width } }).render().asPng());
}

function blank(width, height, color) {
  const png = new PNG({ width, height });
  for (let i = 0; i < png.data.length; i += 4) {
    png.data[i] = color[0];
    png.data[i + 1] = color[1];
    png.data[i + 2] = color[2];
    png.data[i + 3] = color[3];
  }
  return png;
}

function blit(src, dst, sx, sy, sw, sh, dx, dy) {
  PNG.bitblt(src, dst, sx, sy, sw, sh, dx, dy);
}

function down2(src) {
  const w = src.width >> 1;
  const h = src.height >> 1;
  const dst = new PNG({ width: w, height: h });
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      let r = 0, g = 0, b = 0, a = 0;
      for (let oy = 0; oy < 2; oy++) {
        for (let ox = 0; ox < 2; ox++) {
          const i = ((y * 2 + oy) * src.width + (x * 2 + ox)) * 4;
          const pa = src.data[i + 3];
          r += src.data[i] * pa;
          g += src.data[i + 1] * pa;
          b += src.data[i + 2] * pa;
          a += pa;
        }
      }
      const o = (y * w + x) * 4;
      if (a === 0) continue;
      dst.data[o] = Math.round(r / a);
      dst.data[o + 1] = Math.round(g / a);
      dst.data[o + 2] = Math.round(b / a);
      dst.data[o + 3] = Math.round(a / 4);
    }
  }
  return dst;
}

function composite(frame, bg) {
  const out = new PNG({ width: frame.width, height: frame.height });
  for (let i = 0; i < frame.data.length; i += 4) {
    const a = frame.data[i + 3] / 255;
    out.data[i] = Math.round(frame.data[i] * a + bg[0] * (1 - a));
    out.data[i + 1] = Math.round(frame.data[i + 1] * a + bg[1] * (1 - a));
    out.data[i + 2] = Math.round(frame.data[i + 2] * a + bg[2] * (1 - a));
    out.data[i + 3] = 255;
  }
  return out;
}

function linesFor(ch) {
  const zh = {
    hello: [`你好呀，我是${ch.name}，以后由我来提醒你该休息啦！`, "点我一下，可以打开快捷菜单哦"],
    morning: ["早上好，今天也要加油！"],
    noon: ["吃饭了吗？别忘了休息一下眼睛"],
    evening: ["晚上好，今晚打算几点关机？"],
    restday: ["周末啦，可以多玩一会儿～", "今天是休息日，关机时间是 {time}"],
    click: ch.click,
    idle: ["要不要喝口水？", "坐久了，站起来伸个懒腰吧", "今天的待办还有 {count} 件"],
    countdown: ["好的，{minutes} 分钟后关机，到时候我会提醒你", "计时开始，将于 {time} 关机"],
    warn10: ["还有 10 分钟就要关机啦，记得保存文件", "快收尾吧，{time} 关机"],
    warn: ["还有 1 分钟就要关机啦，要不要再玩 10 分钟？", "文件保存好了吗？马上要关机咯"],
    last: ["10、9、8……", "晚安，明天见！"],
    snooze: ["好吧，再给你 {minutes} 分钟，还可以延后 {left} 次", "就一会儿哦"],
    snooze_max: ["不能再延后啦，今天真的该休息了", "已经延后 {count} 次了，早点睡吧"],
    cancel: ["好的，这次不关机了，呼～", "已取消，别熬太晚哦"],
    bye: ["晚安，好梦～", "明天见！"],
    todo: ["该做「{title}」啦", "提醒：{title}"],
    done: ["太棒了，又完成一件！", "干得漂亮"],
    later: ["好的，{minutes} 分钟后再叫你", "先放一放，等会儿提醒你"],
    sleepy: ["好困……", "快到休息时间了，我先打个哈欠"],
    drag: ["哇——飞起来啦", "轻一点～"],
    drop: ["站稳啦", "这里不错"],
    peek: ["我回来啦", "看完了吗？"],
    missed: ["错过了 {time} 的关机计划", "咦，有一次关机被跳过了"],
    error: ["糟糕，关机没成功…… 点我看看原因", "我没有权限关机，需要你帮忙检查一下"],
    holiday: ["{year} 年的节假日安排已更新"],
  };
  const en = {
    hello: [`Hi, I'm ${ch.nameEn}. I'll remind you when it's time to rest.`, "Tap me for the shortcut menu."],
    morning: ["Good morning. You've got this."],
    noon: ["Have you eaten? Rest your eyes for a bit."],
    evening: ["Good evening. What time are we shutting down?"],
    restday: ["It's a rest day. You can stay up a little.", "Rest day shutdown is {time}."],
    click: ch.clickEn,
    idle: ["Want some water?", "You've been sitting a while. Stretch?", "{count} to-dos still open today."],
    countdown: ["Okay. Shutdown in {minutes} minutes.", "Timer started. Shutdown at {time}."],
    warn10: ["10 minutes left. Save your files.", "Wrap up — shutdown at {time}."],
    warn: ["One minute left. Want another 10?", "Files saved? We're about to shut down."],
    last: ["10, 9, 8…", "Good night. See you tomorrow."],
    snooze: ["Alright, {minutes} more minutes. {left} snoozes left.", "Just a little longer."],
    snooze_max: ["No more snoozes. Time to rest.", "Already snoozed {count} times."],
    cancel: ["Okay, not this time.", "Cancelled. Don't stay up too late."],
    bye: ["Good night.", "See you tomorrow."],
    todo: ["Time for “{title}”.", "Reminder: {title}"],
    done: ["Nice, one more done.", "Well done."],
    later: ["Okay, I'll remind you in {minutes} minutes.", "Parking that for later."],
    sleepy: ["So sleepy…", "Almost rest time. *yawn*"],
    drag: ["Whoa— I'm flying.", "Gently, please."],
    drop: ["Landed.", "This spot is nice."],
    peek: ["I'm back.", "All done watching?"],
    missed: ["Missed the {time} shutdown.", "A shutdown plan was skipped."],
    error: ["The shutdown didn't work. Tap me for the reason.", "I don't have permission to shut down."],
    holiday: ["Holiday calendar for {year} is updated."],
  };
  return { zh, en };
}

function packFor(id, name) {
  const states = {};
  for (const state of STATES) {
    states[state.id] = {
      file: `${state.id}.png`,
      frames: state.frames,
      fps: state.fps,
      loop: state.loop,
    };
  }
  return {
    id,
    name,
    version: "1.0.0",
    type: "sprite",
    frame: { w: 192, h: 192, scale: 2 },
    anchor: { x: 96, y: 180 },
    hit: { alpha_threshold: 16 },
    states,
    sounds: { hello: "sounds/hello" },
    lines: { "zh-CN": "lines.zh-CN.json", "en-US": "lines.en-US.json" },
  };
}

function labelRow(text) {
  const svg = `<?xml version="1.0"?>
<svg xmlns="http://www.w3.org/2000/svg" width="${HALF}" height="22">
  <rect width="100%" height="100%" fill="#F7F8FC"/>
  <text x="${HALF / 2}" y="16" text-anchor="middle" font-family="DejaVu Sans, sans-serif" font-size="13" fill="#1D2033">${text}</text>
</svg>`;
  return raster(svg, HALF);
}

if (FRAME_COUNT !== 115) {
  console.error(`expected 115 frames, got ${FRAME_COUNT}`);
  process.exit(1);
}

const shotDir = join(root, "docs/screenshots/pets");
mkdirSync(shotDir, { recursive: true });
const cream = [247, 248, 252];
const posterFrame = {
  idle: 0, blink: 2, groom: 5, walk: 2, happy: 3, talk: 1, alert: 2, sign: 8,
  yawn: 5, sleepy: 2, sleeping: 2, wave: 4, relief: 4, drag: 1, drop: 2, peek: 4,
};

for (const ch of CHARACTERS) {
  const dir = join(root, "public/skins", ch.id);
  mkdirSync(dir, { recursive: true });
  const sheet = blank(HALF * 4, (HALF + 22) * 4, [...cream, 255]);
  const gif = GIFEncoder();
  let index = 0;
  process.stdout.write(`${ch.id}`);
  for (const state of STATES) {
    const strip = blank(PX * state.frames, PX, [0, 0, 0, 0]);
    for (let frame = 0; frame < state.frames; frame++) {
      const png = raster(frameSvg(ch.id, poseAt(state.id, frame, state.frames, ch.id)), PX);
      blit(png, strip, 0, 0, PX, PX, frame * PX, 0);
      const small = down2(png);
      if (state.id === "idle" && frame === 0) {
        writeFileSync(join(dir, "preview.png"), PNG.sync.write(small));
      }
      const flat = composite(small, cream);
      const palette = quantize(flat.data, 48);
      const indexed = applyPalette(flat.data, palette);
      gif.writeFrame(indexed, flat.width, flat.height, { palette, delay: Math.round(1000 / state.fps) });
      if (frame === (posterFrame[state.id] ?? 0)) {
        const col = index % 4;
        const row = Math.floor(index / 4);
        blit(flat, sheet, 0, 0, HALF, HALF, col * HALF, row * (HALF + 22));
        const caption = labelRow(state.id);
        blit(caption, sheet, 0, 0, HALF, 22, col * HALF, row * (HALF + 22) + HALF);
        index += 1;
      }
    }
    writeFileSync(join(dir, `${state.id}.png`), PNG.sync.write(strip));
    process.stdout.write(".");
  }
  gif.finish();
  writeFileSync(join(shotDir, `${ch.id}.gif`), gif.bytes());
  writeFileSync(join(shotDir, `${ch.id}-sheet.png`), PNG.sync.write(sheet));
  writeFileSync(join(dir, "pack.json"), JSON.stringify(packFor(ch.id, ch.name), null, 2) + "\n");
  const lines = linesFor(ch);
  writeFileSync(join(dir, "lines.zh-CN.json"), JSON.stringify(lines.zh, null, 2) + "\n");
  writeFileSync(join(dir, "lines.en-US.json"), JSON.stringify(lines.en, null, 2) + "\n");
  console.log(" ok");
}

console.log(`wrote ${CHARACTERS.length} skins, ${FRAME_COUNT} frames each`);

<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { currentMonitor, getCurrentWindow } from "@tauri-apps/api/window";
import { PhysicalPosition } from "@tauri-apps/api/dpi";
import { api } from "../shared/api";
import { playSound } from "../shared/audio";
import type { AppConfig } from "../shared/types";
import { prefer, type PetAnim } from "./machine";
import { stepFrame, type LoopMode } from "./playback";

interface StateDef {
  file: string;
  frames: number;
  fps: number;
  loop: LoopMode;
}
interface Pack {
  id: string;
  name: string;
  frame: { w: number; h: number; scale: number };
  anchor: { x: number; y: number };
  hit: { alpha_threshold: number };
  states: Record<string, StateDef>;
  sounds?: Record<string, string>;
  lines?: Record<string, string>;
}

const anim = ref<PetAnim>("idle");
const frame = ref(0);
const facing = ref(1);
const bubble = ref("");
const bubbleButtons = ref<Array<{ id: string; label: string }>>([]);
const bubbleRank = ref(0);
const radial = ref(false);
const menu = ref(false);
const dragging = ref(false);
const signText = ref("待办");
const skinId = ref("kitten");
const pack = ref<Pack | null>(null);
const lines = ref<Record<string, string[]>>({});
const scale = ref(1);
const opacity = ref(1);
const spriteEl = ref<HTMLButtonElement | null>(null);
const reduced = ref(false);

const pet = ref({
  clickThrough: true,
  single: "radial",
  double: "main",
  wander: true,
  wanderSec: 45,
  speak: true,
  chatter: "normal",
  bubbleSec: 6,
  sound: true,
  volume: 40,
  sleepyMin: 30,
  fps: 12,
  snap: true,
  quick: 30,
});

let fireAt = 0;
let openTodos = 0;
let lastLine = "";
let bubbleToken = 0;
let frameTimer = 0;
let moodTimer = 0;
let idleSince = Date.now();
let nextBlinkAt = Date.now() + 4000;
let nextGroomAt = Date.now() + 20000;
let nextChatterAt = Date.now() + 25000;
let nextWanderAt = Date.now() + 12000;
let yawnedFor: number | null = null;
let lastYawn = 0;
let wasFullscreen = false;
let todoId = 0;
let pointerDown = false;
let pointerMoved = false;
let dragOrigin = { x: 0, y: 0, sx: 0, sy: 0 };
const images = new Map<string, HTMLImageElement>();
const hitCanvas = document.createElement("canvas");
let unlisten: UnlistenFn[] = [];

const shown = computed<PetAnim>(() => {
  if (bubble.value && anim.value === "idle") return "talk";
  return anim.value;
});
const stateDef = computed(() => pack.value?.states[shown.value] ?? null);
const frameStyle = computed(() => {
  const def = stateDef.value;
  const frames = def?.frames ?? 1;
  const css = 192 * scale.value;
  return {
    backgroundImage: pack.value ? `url(/skins/${skinId.value}/${def?.file ?? "idle.png"})` : "none",
    backgroundPosition: `-${frame.value * css}px 0`,
    backgroundSize: `${frames * css}px ${css}px`,
    width: `${css}px`,
    height: `${css}px`,
    transform: `scaleX(${facing.value})`,
    opacity: String(opacity.value),
    "--scale": String(scale.value),
  };
});
const showSignLabel = computed(() => shown.value === "sign" && frame.value >= 6 && !!signText.value);

function sfx(id: string, skinHello = false) {
  if (skinHello && pack.value?.sounds?.hello) {
    playSound("hello", pet.value.volume, pet.value.sound, `/skins/${skinId.value}/sounds`);
    return;
  }
  playSound(id, pet.value.volume, pet.value.sound);
}

function fill(template: string, vars: Record<string, string | number>) {
  return template.replace(/\{(\w+)\}/g, (_, key) => String(vars[key] ?? ""));
}
function line(key: string, vars: Record<string, string | number> = {}) {
  const list = lines.value[key] ?? [];
  if (!list.length) return "";
  let pick = list[Math.floor(Math.random() * list.length)] ?? "";
  if (list.length > 1 && pick === lastLine) pick = list.find((item) => item !== lastLine) ?? pick;
  lastLine = pick;
  return fill(pick, vars);
}

function say(text: string, buttons: Array<{ id: string; label: string }> = [], rank = 1) {
  if (!text) return;
  if (rank < bubbleRank.value && bubble.value) return;
  bubble.value = text;
  bubbleButtons.value = buttons;
  bubbleRank.value = rank;
  const token = ++bubbleToken;
  if (!buttons.length) {
    window.setTimeout(() => {
      if (token === bubbleToken) {
        bubble.value = "";
        bubbleRank.value = 0;
      }
    }, pet.value.bubbleSec * 1000);
  }
}
function clearBubble() {
  bubble.value = "";
  bubbleButtons.value = [];
  bubbleRank.value = 0;
  bubbleToken += 1;
}

function animIs(state: PetAnim) {
  return anim.value === state;
}

function request(next: PetAnim, force = false) {
  const chosen = force ? next : prefer(anim.value, next);
  if (chosen !== anim.value) {
    anim.value = chosen;
    frame.value = 0;
    if (chosen === "idle") idleSince = Date.now();
  }
}

function settle() {
  const remain = fireAt ? (fireAt - Date.now()) / 1000 : Infinity;
  if (remain <= 10 && remain > 0) request("sleeping", true);
  else if (remain <= pet.value.sleepyMin * 60 && remain > 10) request("sleepy", true);
  else request("idle", true);
}

function scheduleFrame() {
  window.clearTimeout(frameTimer);
  const def = stateDef.value;
  if (!def) return;
  if (reduced.value) return;
  const fps = Math.max(1, Math.min(def.fps, pet.value.fps));
  const playing = shown.value;
  frameTimer = window.setTimeout(() => {
    const step = stepFrame(frame.value, def.frames, def.loop);
    frame.value = step.frame;
    if (step.done && playing === anim.value) onClipDone(playing);
    scheduleFrame();
  }, 1000 / fps);
}

function onClipDone(state: PetAnim) {
  if (state === "wave" || state === "talk") return;
  if (state === "yawn") {
    settle();
    return;
  }
  if (state === "walk") return;
  settle();
}

watch(shown, () => {
  frame.value = 0;
  scheduleFrame();
});

async function loadSkin(id: string, lang: string) {
  const next = id || "kitten";
  try {
    const res = await fetch(`/skins/${next}/pack.json`);
    if (!res.ok) throw new Error(next);
    pack.value = (await res.json()) as Pack;
    skinId.value = next;
  } catch {
    if (next !== "kitten") return loadSkin("kitten", lang);
    return;
  }
  const file = lang.startsWith("en") ? "lines.en-US.json" : "lines.zh-CN.json";
  try {
    const res = await fetch(`/skins/${skinId.value}/${file}`);
    lines.value = res.ok ? ((await res.json()) as Record<string, string[]>) : {};
  } catch {
    lines.value = {};
  }
  images.clear();
  frame.value = 0;
  scheduleFrame();
}

function applyConfig(config: AppConfig) {
  const p = config.pet ?? {};
  const countdown = config.countdown ?? {};
  const quick = Array.isArray(countdown.quick_minutes) ? (countdown.quick_minutes as number[]) : [30];
  skinId.value = String(p.skin ?? "kitten");
  scale.value = Number(p.scale ?? 1) || 1;
  opacity.value = Math.min(1, Math.max(0.3, Number(p.opacity ?? 100) / 100));
  const lang = String(config.general?.language ?? "system");
  pet.value = {
    clickThrough: p.click_through !== false,
    single: String(p.single_click ?? "radial"),
    double: String(p.double_click ?? "main"),
    wander: p.wander !== false,
    wanderSec: Number(p.wander_interval_sec ?? 45),
    speak: p.speak !== false,
    chatter: String(p.chatter_level ?? "normal"),
    bubbleSec: Number(p.bubble_seconds ?? 6),
    sound: p.sound_enabled !== false,
    volume: Number(p.sound_volume ?? 40),
    sleepyMin: Number(p.sleepy_start_min ?? 30),
    fps: Number(p.fps ?? 12),
    snap: p.snap_to_edge !== false,
    quick: quick[0] ?? 30,
  };
  const resolved = lang === "en-US" || (lang === "system" && navigator.language.toLowerCase().startsWith("en")) ? "en" : "zh";
  void loadSkin(skinId.value, resolved);
}

function mood() {
  if (!fireAt || dragging.value) return;
  const remain = (fireAt - Date.now()) / 1000;
  if (remain <= 0) return;
  if (remain <= 10) {
    if (!["wave", "alert", "sign", "drag", "drop"].includes(anim.value)) request("sleeping");
    return;
  }
  if (remain <= pet.value.sleepyMin * 60) {
    const bucket = Math.floor(remain / 300);
    if (yawnedFor !== bucket && Date.now() - lastYawn > 4000 && anim.value !== "yawn") {
      yawnedFor = bucket;
      lastYawn = Date.now();
      request("yawn", true);
      say(line("sleepy"), [], 2);
      sfx("pet-yawn");
      return;
    }
    if (anim.value === "idle") request("sleepy");
    return;
  }
  yawnedFor = null;
  if (anim.value === "sleepy" || anim.value === "sleeping") request("idle", true);
}

function idleHabits() {
  const now = Date.now();
  if (anim.value !== "idle" || bubbleButtons.value.length || radial.value || dragging.value) {
    if (anim.value !== "idle") idleSince = now;
    return;
  }
  if (now >= nextBlinkAt) {
    nextBlinkAt = now + 3000 + Math.random() * 3000;
    request("blink");
  }
  const groomGap = pet.value.chatter === "lively" ? 12000 : pet.value.chatter === "quiet" ? 40000 : 20000;
  if (now - idleSince > groomGap && now >= nextGroomAt) {
    nextGroomAt = now + groomGap;
    request("groom");
  }
  if (pet.value.speak && now >= nextChatterAt) {
    const gap = pet.value.chatter === "lively" ? 18000 : pet.value.chatter === "quiet" ? 70000 : 40000;
    nextChatterAt = now + gap;
    say(line("idle", { count: openTodos }), [], 1);
  }
  if (pet.value.wander && now >= nextWanderAt) {
    nextWanderAt = now + pet.value.wanderSec * 1000 * (0.7 + Math.random() * 0.6);
    void wander();
  }
}

async function wander() {
  if (anim.value !== "idle") return;
  let win;
  try {
    win = getCurrentWindow();
  } catch {
    request("walk", true);
    window.setTimeout(() => {
      if (animIs("walk")) settle();
    }, 2400);
    return;
  }
  const pos = await win.outerPosition();
  const monitor = await currentMonitor();
  const size = await win.outerSize();
  if (!monitor) return;
  const dir = Math.random() > 0.5 ? 1 : -1;
  facing.value = dir;
  request("walk", true);
  const minX = monitor.position.x;
  const maxX = monitor.position.x + monitor.size.width - size.width;
  for (let step = 1; step <= 8; step++) {
    await new Promise((resolve) => window.setTimeout(resolve, 140));
    if (!animIs("walk")) return;
    const x = Math.min(maxX, Math.max(minX, pos.x + dir * 14 * step));
    await win.setPosition(new PhysicalPosition(x, pos.y));
  }
  if (animIs("walk")) settle();
}

function imageOf(state: PetAnim) {
  const file = pack.value?.states[state]?.file;
  if (!file) return null;
  const src = `/skins/${skinId.value}/${file}`;
  let image = images.get(src);
  if (!image) {
    image = new Image();
    image.src = src;
    images.set(src, image);
  }
  return image;
}

function alphaHit(localX: number, localY: number, width: number, height: number) {
  const image = imageOf(shown.value);
  const threshold = pack.value?.hit.alpha_threshold ?? 16;
  if (!image || !image.complete || !image.naturalWidth) {
    return localY > height * 0.35;
  }
  const framePx = image.naturalHeight;
  hitCanvas.width = framePx;
  hitCanvas.height = framePx;
  const ctx = hitCanvas.getContext("2d", { willReadFrequently: true });
  if (!ctx) return true;
  ctx.clearRect(0, 0, framePx, framePx);
  ctx.drawImage(image, frame.value * framePx, 0, framePx, framePx, 0, 0, framePx, framePx);
  const px = Math.max(0, Math.min(framePx - 1, Math.floor((localX / width) * framePx)));
  const py = Math.max(0, Math.min(framePx - 1, Math.floor((localY / height) * framePx)));
  return (ctx.getImageData(px, py, 1, 1).data[3] ?? 0) >= threshold;
}

let clicks = 0;
function onClick() {
  if (pointerMoved) {
    pointerMoved = false;
    return;
  }
  clicks += 1;
  window.setTimeout(() => {
    const count = clicks;
    clicks = 0;
    if (count >= 2) {
      if (pet.value.double === "radial") radial.value = !radial.value;
      else if (pet.value.double === "main") void api.focusMain().catch(() => {});
      return;
    }
    sfx("pet-click");
    if (anim.value === "idle" || anim.value === "sleepy") request("happy");
    if (pet.value.single === "main") void api.focusMain().catch(() => {});
    else if (pet.value.single === "radial") {
      radial.value = !radial.value;
      menu.value = false;
      if (radial.value) say(line("click"), [], 1);
    }
  }, 220);
}

function onContext() {
  menu.value = !menu.value;
  radial.value = false;
}

async function onDown(ev: PointerEvent) {
  if (ev.button !== 0) return;
  pointerDown = true;
  pointerMoved = false;
  dragOrigin = { x: ev.screenX, y: ev.screenY, sx: 0, sy: 0 };
  try {
    const pos = await getCurrentWindow().outerPosition();
    dragOrigin.sx = pos.x;
    dragOrigin.sy = pos.y;
  } catch {
    pointerDown = false;
  }
  (ev.currentTarget as HTMLElement).setPointerCapture?.(ev.pointerId);
}
async function onMove(ev: PointerEvent) {
  if (!pointerDown) return;
  const dx = ev.screenX - dragOrigin.x;
  const dy = ev.screenY - dragOrigin.y;
  if (!pointerMoved && Math.hypot(dx, dy) < 5) return;
  if (!pointerMoved) {
    pointerMoved = true;
    dragging.value = true;
    radial.value = false;
    request("drag", true);
    say(line("drag"), [], 2);
  }
  try {
    await getCurrentWindow().setPosition(new PhysicalPosition(dragOrigin.sx + dx, dragOrigin.sy + dy));
  } catch {
    /* 浏览器预览没有窗口 */
  }
}
async function onUp() {
  if (!pointerDown) return;
  pointerDown = false;
  if (!dragging.value) return;
  dragging.value = false;
  request("drop", true);
  sfx("drop");
  say(line("drop"), [], 2);
  try {
    const win = getCurrentWindow();
    if (pet.value.snap) {
      const monitor = await currentMonitor();
      const size = await win.outerSize();
      const pos = await win.outerPosition();
      if (monitor) {
        const margin = 24 * (monitor.scaleFactor || 1);
        let x = pos.x;
        let y = pos.y;
        const left = monitor.position.x;
        const top = monitor.position.y;
        const right = left + monitor.size.width - size.width;
        const bottom = top + monitor.size.height - size.height;
        if (Math.abs(x - left) <= margin) x = left;
        if (Math.abs(right - x) <= margin) x = right;
        if (Math.abs(y - top) <= margin) y = top;
        if (Math.abs(bottom - y) <= margin) y = bottom;
        if (x !== pos.x || y !== pos.y) await win.setPosition(new PhysicalPosition(x, y));
      }
    }
    const saved = await win.outerPosition();
    await api.savePetPos(saved.x, saved.y);
  } catch {
    /* 预览 */
  }
}

async function act(id: string) {
  if (id === "snooze") {
    await api.snooze().catch(() => {});
  } else if (id === "cancel") {
    await api.cancelPlan().catch(() => {});
  } else if (id === "quick") {
    await api.startCountdown(pet.value.quick).catch(() => {});
    say(line("countdown", { minutes: pet.value.quick }), [], 2);
  } else if (id === "main" || id === "settings") {
    await api.focusMain().catch(() => {});
  } else if (id === "hide") {
    await api.petEnabled(false).catch(() => {});
  } else if (id === "todo-done" && todoId) {
    await api.completeTodo(todoId).catch(() => {});
    request("happy", true);
    say(line("done"), [], 2);
    sfx("done");
  } else if (id === "todo-later" && todoId) {
    await api.snoozeTodo(todoId).catch(() => {});
    say(line("later", { minutes: 10 }), [], 2);
  } else if (id.startsWith("skin:")) {
    await api.setConfig({ "pet.skin": id.slice(5) }).catch(() => {});
  }
  radial.value = false;
  menu.value = false;
  clearBubble();
}

onMounted(async () => {
  reduced.value = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false;
  const config = await api.config().catch(() => null);
  if (config) applyConfig(config);
  else await loadSkin("kitten", "zh");
  const dash = await api.dashboard().catch(() => null);
  if (dash?.next) fireAt = dash.next.fire_at_ms;
  openTodos = dash?.open_todos ?? 0;
  say(line("hello"), [], 1);
  sfx("pet-hello", true);
  scheduleFrame();
  moodTimer = window.setInterval(() => {
    mood();
    idleHabits();
  }, 1000);

  const listeners = [
    listen<{ x: number; y: number; inside: boolean }>("pet://cursor", async (e) => {
      if (!pet.value.clickThrough || radial.value || menu.value || dragging.value || bubbleButtons.value.length) {
        await api.ignoreCursor(false).catch(() => {});
        return;
      }
      const el = spriteEl.value;
      if (!el || !e.payload.inside) {
        await api.ignoreCursor(true).catch(() => {});
        return;
      }
      const dpr = window.devicePixelRatio || 1;
      const rect = el.getBoundingClientRect();
      const x = e.payload.x / dpr - rect.left;
      const y = e.payload.y / dpr - rect.top;
      const hit = x >= 0 && y >= 0 && x < rect.width && y < rect.height && alphaHit(x, y, rect.width, rect.height);
      await api.ignoreCursor(!hit).catch(() => {});
    }),
    listen("config://changed", async () => {
      const next = await api.config().catch(() => null);
      if (next) applyConfig(next);
    }),
    listen<{ fire_at_ms?: number } | null>("schedule://next-changed", async (e) => {
      fireAt = e.payload?.fire_at_ms ?? 0;
      if (!fireAt) {
        const dash = await api.dashboard().catch(() => null);
        fireAt = dash?.next?.fire_at_ms ?? 0;
        openTodos = dash?.open_todos ?? openTodos;
      }
    }),
    listen<{ remainSec?: number; isLast?: boolean }>("shutdown://warning", (e) => {
      const sec = e.payload.remainSec ?? 60;
      request("alert", true);
      const buttons = sec <= 90
        ? [
            { id: "snooze", label: "延后 10 分钟" },
            { id: "cancel", label: "取消本次" },
          ]
        : [];
      say(line(sec <= 90 ? "warn" : "warn10"), buttons, 4);
    }),
    listen("shutdown://executing", () => {
      request("wave", true);
      say(line("bye"), [], 4);
      sfx("goodbye");
    }),
    listen<{ minutes?: number; left?: number }>("shutdown://snoozed", (e) => {
      request("relief", true);
      const left = e.payload.left ?? 0;
      say(left <= 0 ? line("snooze_max", { count: 3 }) : line("snooze", { minutes: e.payload.minutes ?? 10, left }), [], 3);
      sfx("relief");
    }),
    listen("shutdown://cancelled", () => {
      request("relief", true);
      say(line("cancel"), [], 3);
      sfx("relief");
    }),
    listen<{ id?: number; title?: string }>("todo://due", (e) => {
      todoId = e.payload.id ?? 0;
      signText.value = e.payload.title ?? "待办";
      if (bubbleRank.value < 4) request("sign", true);
      say(line("todo", { title: signText.value }), [
        { id: "todo-done", label: "完成" },
        { id: "todo-later", label: "稍后" },
      ], 3);
      sfx("todo-ding");
    }),
    listen("shutdown://missed", () => say(line("missed"), [], 2)),
    listen("shutdown://error", () => {
      say(line("error"), [], 3);
      sfx("error");
    }),
    listen<{ active?: boolean }>("pet://fullscreen", (e) => {
      if (e.payload.active) {
        wasFullscreen = true;
        return;
      }
      if (wasFullscreen) {
        wasFullscreen = false;
        request("peek", true);
        say(line("peek"), [], 2);
      }
    }),
  ];
  unlisten = (await Promise.all(listeners)).filter((fn): fn is UnlistenFn => typeof fn === "function");
});

onUnmounted(() => {
  window.clearTimeout(frameTimer);
  window.clearInterval(moodTimer);
  unlisten.forEach((fn) => fn());
});
</script>

<template>
  <div class="stage" @contextmenu.prevent="onContext">
    <div v-if="bubble" class="bubble">
      <p>{{ bubble }}</p>
      <div v-if="bubbleButtons.length" class="row">
        <button v-for="btn in bubbleButtons" :key="btn.id" @click="act(btn.id)">{{ btn.label }}</button>
      </div>
    </div>
    <div v-if="radial" class="radial">
      <button @click="act('quick')">{{ pet.quick }} 分钟后关机</button>
      <button @click="act('cancel')">取消关机</button>
      <button @click="act('main')">待办</button>
      <button @click="act('settings')">设置</button>
      <button @click="radial = false">收起</button>
    </div>
    <div v-if="menu" class="menu">
      <button @click="act('main')">打开主窗口</button>
      <button @click="act('hide')">隐藏宠物</button>
      <button v-for="skin in ['kitten', 'fox', 'penguin', 'cloud']" :key="skin" @click="act('skin:' + skin)">换{{ skin }}</button>
      <button @click="menu = false">关闭菜单</button>
    </div>
    <button
      ref="spriteEl"
      class="sprite"
      :style="frameStyle"
      :aria-label="pack?.name ?? '桌宠'"
      @click="onClick"
      @pointerdown="onDown"
      @pointermove="onMove"
      @pointerup="onUp"
      @pointercancel="onUp"
    >
      <span v-if="showSignLabel" class="sign-label">{{ signText }}</span>
    </button>
  </div>
</template>

<style scoped>
.stage { width: 100vw; height: 100vh; position: relative; background: transparent; }
.sprite {
  position: absolute;
  left: 30%;
  bottom: 24px;
  border: 0;
  padding: 0;
  background-color: transparent;
  background-repeat: no-repeat;
  cursor: grab;
  image-rendering: auto;
}
.sign-label {
  position: absolute;
  left: 27%;
  top: 4%;
  width: 40%;
  height: 16%;
  display: flex;
  align-items: center;
  justify-content: center;
  text-align: center;
  font-size: calc(12px * var(--scale, 1));
  line-height: 1.15;
  color: #6b4e32;
  pointer-events: none;
  overflow: hidden;
}
.bubble, .menu, .radial {
  position: absolute;
  left: 24px;
  right: 24px;
  background: white;
  border-radius: 16px;
  padding: 10px 12px;
  box-shadow: var(--shadow);
  border: 1px solid var(--border);
}
.bubble { top: 16px; }
.radial, .menu { top: 108px; display: flex; flex-wrap: wrap; gap: 6px; }
.bubble p { margin: 0 0 6px; font-size: 13px; line-height: 20px; }
button { border: 1px solid var(--border); background: white; border-radius: 999px; padding: 4px 8px; cursor: pointer; }
</style>

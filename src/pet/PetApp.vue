<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { PhysicalPosition } from "@tauri-apps/api/dpi";
import { api } from "../shared/api";
import { prefer, type PetAnim } from "./machine";

const anim = ref<PetAnim>("idle");
const frame = ref(0);
const facing = ref(1);
const bubble = ref("");
const bubbleButtons = ref<Array<{ id: string; label: string }>>([]);
const radial = ref(false);
const menu = ref(false);
const dragging = ref(false);
let dragX = 0;
let dragY = 0;
let originX = 0;
let originY = 0;
let timer = 0;
let unlisten: UnlistenFn[] = [];
const strips: Record<PetAnim, number> = { idle: 6, walk: 6, sleepy: 6, wave: 6, sign: 4, drag: 4 };

const frameStyle = computed(() => ({
  backgroundImage: `url(/skins/kitten/${anim.value}.png)`,
  backgroundPosition: `-${frame.value * 192}px 0`,
  backgroundSize: `${strips[anim.value] * 192}px 192px`,
  transform: `scaleX(${facing.value})`,
}));

function say(text: string, buttons: Array<{ id: string; label: string }> = []) {
  bubble.value = text;
  bubbleButtons.value = buttons;
  if (!buttons.length) window.setTimeout(() => {
    if (bubble.value === text) bubble.value = "";
  }, 6000);
}

function setAnim(next: PetAnim) {
  if (anim.value === next) return;
  anim.value = prefer(anim.value, next) === next || rankSafe(next) ? next : anim.value;
  if (next === "wave" || next === "sign" || next === "drag" || next === "sleepy") anim.value = next;
  frame.value = 0;
}
function rankSafe(next: PetAnim) {
  return next === "idle" || next === "walk";
}

onMounted(async () => {
  say("你好呀，我是晚晚，以后由我来提醒你该休息啦！");
  timer = window.setInterval(() => {
    frame.value = (frame.value + 1) % strips[anim.value];
    if (anim.value === "wave" && frame.value === 0) anim.value = "idle";
  }, 160);
  window.setInterval(() => {
    if (anim.value === "idle" && Math.random() < 0.25) {
      anim.value = "walk";
      facing.value = Math.random() > 0.5 ? 1 : -1;
      window.setTimeout(() => {
        if (anim.value === "walk") anim.value = "idle";
      }, 2400);
    }
  }, 8000);
  unlisten = [
    await listen<{ x: number; y: number; inside: boolean }>("pet://cursor", async (e) => {
      if (radial.value || menu.value || dragging.value || bubbleButtons.value.length) {
        await api.ignoreCursor(false);
        return;
      }
      const hit = e.payload.inside && e.payload.y > 180 && e.payload.x > 120 && e.payload.x < 360;
      await api.ignoreCursor(!hit);
    }),
    await listen<{ remainSec?: number; origin?: string }>("shutdown://warning", (e) => {
      setAnim("sign");
      const sec = e.payload.remainSec ?? 60;
      say(sec <= 60 ? "还有 1 分钟就要关机啦，要不要再玩 10 分钟？" : "快收尾吧，记得保存文件。", [
        { id: "snooze", label: "延后 10 分钟" },
        { id: "cancel", label: "取消本次" },
      ]);
    }),
    await listen("shutdown://executing", () => {
      setAnim("wave");
      say("晚安，好梦～");
    }),
    await listen("shutdown://cancelled", () => {
      setAnim("idle");
      say("好的，这次不关机了，呼～");
    }),
    await listen<{ title?: string }>("todo://due", (e) => {
      setAnim("sign");
      say(`该做「${e.payload.title ?? "待办"}」啦`, [
        { id: "todo-done", label: "完成" },
        { id: "todo-later", label: "稍后" },
      ]);
    }),
  ];
});
onUnmounted(() => {
  window.clearInterval(timer);
  unlisten.forEach((fn) => fn());
});

let clicks = 0;
function onClick() {
  clicks += 1;
  window.setTimeout(() => {
    if (clicks >= 2) {
      api.focusMain();
      radial.value = false;
    } else if (clicks === 1) {
      radial.value = !radial.value;
      menu.value = false;
      if (radial.value) say("喵？要做什么呢");
    }
    clicks = 0;
  }, 220);
}
function onContext() {
  menu.value = !menu.value;
  radial.value = false;
}
async function onDown(ev: PointerEvent) {
  if (ev.button !== 0) return;
  dragging.value = true;
  setAnim("drag");
  say("轻一点～");
  const win = getCurrentWindow();
  const pos = await win.outerPosition();
  dragX = ev.screenX;
  dragY = ev.screenY;
  originX = pos.x;
  originY = pos.y;
}
async function onMove(ev: PointerEvent) {
  if (!dragging.value) return;
  const win = getCurrentWindow();
  await win.setPosition(new PhysicalPosition(originX + (ev.screenX - dragX), originY + (ev.screenY - dragY)));
}
async function onUp() {
  if (!dragging.value) return;
  dragging.value = false;
  setAnim("idle");
  say("站稳啦");
  const pos = await getCurrentWindow().outerPosition();
  await api.savePetPos(pos.x, pos.y);
}
async function act(id: string) {
  if (id === "snooze") await api.snooze();
  if (id === "cancel") await api.cancelPlan();
  if (id === "30") await api.startCountdown(30);
  if (id === "main" || id === "settings") await api.focusMain();
  if (id === "hide") await api.petEnabled(false);
  radial.value = false;
  menu.value = false;
  bubbleButtons.value = [];
}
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
      <button @click="act('30')">30 分钟后关机</button>
      <button @click="act('cancel')">取消关机</button>
      <button @click="act('main')">待办</button>
      <button @click="act('settings')">设置</button>
      <button @click="radial = false">更多</button>
    </div>
    <div v-if="menu" class="menu">
      <button @click="act('main')">打开主窗口</button>
      <button @click="act('hide')">隐藏宠物</button>
      <button @click="menu = false">关闭菜单</button>
    </div>
    <button class="sprite" :style="frameStyle" aria-label="晚晚" @click="onClick" @pointerdown="onDown" @pointermove="onMove" @pointerup="onUp" />
  </div>
</template>

<style scoped>
.stage { width: 100vw; height: 100vh; position: relative; background: transparent; }
.sprite {
  position: absolute;
  left: 144px;
  bottom: 24px;
  width: 192px;
  height: 192px;
  border: 0;
  padding: 0;
  background-color: transparent;
  background-repeat: no-repeat;
  cursor: grab;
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
.radial, .menu { top: 120px; display: flex; flex-wrap: wrap; gap: 6px; }
.bubble p { margin: 0 0 6px; font-size: 13px; line-height: 20px; }
button { border: 1px solid var(--border); background: white; border-radius: 999px; padding: 4px 8px; cursor: pointer; }
</style>

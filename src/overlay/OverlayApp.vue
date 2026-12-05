<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api } from "../shared/api";

interface CardTodo {
  id: number;
  title: string;
  due_ms?: number | null;
  status: string;
}

const todos = ref<CardTodo[]>([]);
const opacity = ref(82);
const fontSize = ref(14);
const locked = ref(false);
let unlisten: UnlistenFn[] = [];

const alpha = computed(() => Math.min(1, Math.max(0.2, opacity.value / 100)));

function clock(ms?: number | null) {
  if (!ms) return "";
  const d = new Date(ms);
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

async function load() {
  const [items, look] = await Promise.all([api.overlayTodos(), api.overlayAppearance()]);
  todos.value = items;
  opacity.value = look.opacity;
  fontSize.value = look.font_size;
  locked.value = look.locked;
}

async function complete(todo: CardTodo) {
  if (todo.status !== "open") return;
  await api.completeTodo(todo.id);
  await load();
}

async function drag(ev: MouseEvent) {
  if (locked.value || ev.button !== 0) return;
  await getCurrentWindow().startDragging();
}

async function remember() {
  const win = getCurrentWindow();
  const pos = await win.outerPosition();
  const size = await win.innerSize();
  const scale = await win.scaleFactor();
  await api.saveOverlayBounds(pos.x, pos.y, Math.round(size.width / scale), Math.round(size.height / scale));
}

onMounted(async () => {
  await load();
  const win = getCurrentWindow();
  unlisten = [
    await listen("todo://changed", () => load()),
    await listen("config://changed", () => load()),
    await win.onMoved(() => remember()),
    await win.onResized(() => remember()),
  ];
});
onUnmounted(() => unlisten.forEach((fn) => fn()));
</script>

<template>
  <main class="card" :style="{ '--alpha': String(alpha), fontSize: fontSize + 'px' }">
    <header :class="{ locked }" @mousedown="drag">
      <strong>今日待办</strong>
      <button type="button" @mousedown.stop @click="api.showTodos()">打开待办</button>
    </header>
    <ul v-if="todos.length">
      <li v-for="todo in todos" :key="todo.id" :class="{ done: todo.status === 'done' }">
        <button class="box" type="button" :aria-label="todo.status === 'done' ? '已完成' : '完成 ' + todo.title" @click="complete(todo)">
          {{ todo.status === "done" ? "✓" : "" }}
        </button>
        <span class="title">{{ todo.title }}</span>
        <time v-if="todo.due_ms">{{ clock(todo.due_ms) }}</time>
      </li>
    </ul>
    <p v-else class="empty">今天没有要显示的待办</p>
  </main>
</template>

<style scoped>
:global(html), :global(body), :global(#app) {
  margin: 0;
  height: 100%;
  background: transparent;
}
.card {
  height: 100%;
  box-sizing: border-box;
  display: flex;
  flex-direction: column;
  color: var(--text);
  background: rgba(255, 255, 255, var(--alpha));
  backdrop-filter: blur(18px) saturate(1.25);
  -webkit-backdrop-filter: blur(18px) saturate(1.25);
  border: 1px solid rgba(255, 255, 255, 0.55);
  border-radius: 16px;
  box-shadow: 0 10px 30px rgba(29, 32, 51, 0.16);
  overflow: hidden;
}
header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 10px 12px 8px;
  cursor: grab;
  user-select: none;
}
header.locked { cursor: default; }
header strong { font-size: 1.05em; }
header button, .box {
  border: 1px solid rgba(79, 91, 213, 0.35);
  background: rgba(255, 255, 255, 0.7);
  color: var(--primary);
  border-radius: 999px;
  padding: 3px 8px;
  cursor: pointer;
}
ul { list-style: none; margin: 0; padding: 0 8px 10px; overflow: auto; }
li {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 4px;
  border-top: 1px solid rgba(227, 230, 242, 0.9);
}
.box {
  width: 18px;
  height: 18px;
  padding: 0;
  border-radius: 5px;
  flex: none;
}
.title { flex: 1; min-width: 0; }
.done .title { color: var(--muted); text-decoration: line-through; }
time { color: var(--muted); font-variant-numeric: tabular-nums; }
.empty { margin: 8px 14px 14px; color: var(--muted); }
</style>

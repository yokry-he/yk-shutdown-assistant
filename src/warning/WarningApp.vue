<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { api } from "../shared/api";
import { actionLabel, formatRemain, remainTone } from "../shared/types";

interface WarnTodo { id: number; title: string; due_at?: number | null }
interface WarnPayload {
  targetAt: number;
  remainSec: number;
  isLast: boolean;
  origin: string;
  action: string;
  todos: WarnTodo[];
  snoozeLeft: number;
  snoozeMinutes: number;
  allowCancel: boolean;
  dryRun: boolean;
}

const payload = ref<WarnPayload | null>(null);
const now = ref(Date.now());
const message = ref("");
let timer = 0;
let unlisten: UnlistenFn[] = [];

const remain = computed(() => {
  if (!payload.value) return 0;
  return Math.max(0, Math.floor((payload.value.targetAt - now.value) / 1000));
});
const tone = computed(() => remainTone(remain.value));

onMounted(async () => {
  timer = window.setInterval(() => (now.value = Date.now()), 200);
  const state = await api.warningState();
  const plan = state.plan as { fire_at_ms: number; origin: string; action: string; snooze_left: number } | null;
  if (plan) {
    payload.value = {
      targetAt: plan.fire_at_ms,
      remainSec: Math.max(0, Math.floor((plan.fire_at_ms - Date.now()) / 1000)),
      isLast: true,
      origin: plan.origin,
      action: plan.action,
      todos: (state.todos as WarnTodo[] | undefined) ?? [],
      snoozeLeft: plan.snooze_left,
      snoozeMinutes: Number(state.snoozeMinutes ?? 10),
      allowCancel: state.allowCancel !== false,
      dryRun: state.dryRun === true,
    };
  }
  unlisten = [
    await listen<WarnPayload>("shutdown://warning", (e) => {
      payload.value = e.payload;
    }),
    await listen("shutdown://snoozed", () => window.close()),
    await listen("shutdown://cancelled", () => window.close()),
  ];
});
onUnmounted(() => {
  window.clearInterval(timer);
  unlisten.forEach((fn) => fn());
});

async function snooze() {
  try {
    const left = await api.snooze();
    message.value = `已延后，还可以延后 ${left} 次`;
  } catch (err) {
    message.value = String(err);
  }
}
async function cancel() {
  if (payload.value && remain.value <= 0) return;
  await api.cancelPlan();
}
async function shutdownImmediately() {
  await api.shutdownNow();
}
</script>

<template>
  <main>
    <p class="kicker">{{ payload?.origin ?? "即将关机" }} · {{ actionLabel(payload?.action ?? "shutdown") }}</p>
    <p class="clock mono" :class="tone">{{ formatRemain(remain) }}</p>
    <p v-if="tone === 'danger'">即将关机</p>
    <p v-if="payload?.dryRun" class="tag">演习模式，到点不会真的关机</p>
    <div class="bar"><span :class="tone" /></div>
    <p v-if="payload?.todos?.length">还有 {{ payload.todos.length }} 件待办没有完成：</p>
    <ul>
      <li v-for="todo in payload?.todos ?? []" :key="todo.id">{{ todo.title }}</li>
    </ul>
    <p v-if="message" class="msg">{{ message }}</p>
    <div class="row">
      <button :disabled="(payload?.snoozeLeft ?? 0) <= 0" @click="snooze">
        延后 {{ payload?.snoozeMinutes ?? 10 }} 分钟<span v-if="payload">（剩 {{ payload.snoozeLeft }} 次）</span>
      </button>
      <button v-if="payload?.allowCancel !== false" @click="cancel">取消本次</button>
      <button class="danger" @click="shutdownImmediately">立即关机</button>
    </div>
  </main>
</template>

<style scoped>
html, body, #app { background: transparent; }
main { margin: 8px; background: white; border-radius: 16px; padding: 16px 16px 14px; box-shadow: var(--shadow); border: 1px solid var(--border); }
.kicker, .msg { color: var(--muted); margin: 0 0 4px; font-size: 12px; }
.clock { margin: 0; font-size: 40px; line-height: 48px; }
.clock.primary { color: var(--primary); }
.clock.warn { color: var(--warn); }
.clock.danger { color: var(--danger); }
.tag { color: var(--primary); font-size: 12px; }
.bar { height: 8px; background: #eef0f6; border-radius: 99px; overflow: hidden; }
.bar span { display: block; height: 100%; width: 92%; background: var(--primary); }
.bar span.warn { background: var(--warn); }
.bar span.danger { background: var(--danger); }
ul { margin: 6px 0; padding-left: 18px; }
.row { display: flex; flex-wrap: wrap; gap: 6px; }
button { border: 1px solid var(--border); background: white; border-radius: 8px; padding: 6px 8px; cursor: pointer; }
button.danger { background: var(--danger); color: white; border-color: var(--danger); }
button:disabled { opacity: 0.45; }
</style>

<script setup lang="ts">
import { computed, ref } from "vue";
import { useRouter } from "vue-router";
import { useAppStore } from "../../stores/app";
import { api } from "../../shared/api";
import { actionLabel, formatClock, formatRemain, remainTone } from "../../shared/types";
import type { LivePlan } from "../../shared/types";

const store = useAppStore();
const router = useRouter();
const custom = ref(60);
const busy = ref(false);

const plan = computed(() => store.dashboard?.next ?? null);
const remain = computed(() => store.remainSec);
const tone = computed(() => (plan.value ? remainTone(remain.value) : "primary"));
const openTodos = computed(() => store.todos.filter((t) => t.status === "open"));
const listedTodos = computed(() => store.todos.filter((t) => t.status !== "archived").length);

function countdownSpan(current: LivePlan): number {
  const postponed = current.name.match(/^已延后\s*(\d+)/);
  if (postponed) return Math.max(60, Number(postponed[1]) * 60);
  if (current.snooze_used > 0) return Math.max(60, (store.dashboard?.snooze_minutes ?? 10) * 60);
  const minutes = current.name.match(/(\d+)/);
  if (minutes) return Math.max(60, Number(minutes[1]) * 60);
  return 60;
}

function barPercent(sec: number): number {
  const current = plan.value;
  if (!current) return 0;
  const span = current.kind === "countdown" ? countdownSpan(current) : 3600;
  return Math.min(100, Math.max(0, (1 - sec / span) * 100));
}

async function countdown(minutes: number) {
  busy.value = true;
  try {
    await api.startCountdown(minutes);
    await store.refresh();
  } finally {
    busy.value = false;
  }
}
async function snooze() {
  await api.snooze();
  await store.refresh();
}
async function skip() {
  await api.skipTonight();
  await store.refresh();
}
async function toggle(id: number) {
  await api.completeTodo(id);
}
</script>

<template>
  <section class="home">
    <div class="primary-col">
      <article class="hero">
        <p class="kicker">{{ plan ? plan.origin : "下一次关机" }}</p>
        <p class="clock mono" :class="tone">{{ plan ? formatRemain(remain) : "--:--" }}</p>
        <p v-if="plan">
          将于 {{ formatClock(plan.fire_at_ms) }} {{ actionLabel(plan.action) }}
          <span v-if="plan.wake_grace"> · 刚从睡眠中醒来，宽限倒计时</span>
          <span v-if="store.dashboard?.dry_run"> · 演习，不会真的关机</span>
        </p>
        <p v-else>还没有关机计划。可以用下面的快捷倒计时，或到规则页设定每天的时间。</p>
        <div class="bar"><span :class="tone" :style="{ width: barPercent(remain) + '%' }" /></div>
        <div class="row">
          <button :disabled="!plan || busy" @click="snooze">延后 {{ store.dashboard?.snooze_minutes ?? 10 }} 分钟</button>
          <button :disabled="!plan" @click="skip">跳过本次</button>
          <button @click="router.push('/rules')">修改时间</button>
        </div>
      </article>

      <h2>快速倒计时</h2>
      <div class="chips">
        <button v-for="m in store.dashboard?.quick_minutes ?? [15, 30, 60, 120]" :key="m" :disabled="busy" @click="countdown(m)">{{ m }} 分</button>
        <label class="custom">
          <input v-model.number="custom" type="number" min="1" max="1440" />
          分钟
          <button class="primary" :disabled="busy" @click="countdown(custom)">开始</button>
        </label>
      </div>
      <p v-if="plan" class="muted">将于 {{ formatClock(plan.fire_at_ms) }} {{ actionLabel(plan.action) }}</p>

      <h2>今天 · {{ store.dashboard?.day.label ?? "读取中" }}</h2>
      <button class="link" @click="router.push('/rules')">查看每日规则和工作日 / 休息日时间</button>
      <p v-if="store.dashboard?.last_error" class="err">{{ store.dashboard.last_error }}</p>
    </div>

    <aside class="todo-col">
      <header>
        <h2>今日待办 {{ openTodos.length }}/{{ listedTodos }}</h2>
        <button class="link" @click="router.push('/todos')">全部待办</button>
      </header>
      <ul class="todos">
        <li v-for="todo in openTodos" :key="todo.id">
          <button class="check" @click="toggle(todo.id)">完成</button>
          <span>{{ todo.title }}</span>
          <em>{{ todo.due_at ? formatClock(todo.due_at) : "无提醒" }}</em>
        </li>
        <li v-if="!openTodos.length" class="muted">今天没有未完成的待办。</li>
      </ul>
    </aside>
  </section>
</template>

<style scoped>
.home { min-width: 0; }
.hero { background: white; border: 1px solid var(--border); border-radius: 16px; padding: 22px 24px; box-shadow: var(--shadow); }
.kicker { margin: 0; color: var(--muted); }
.clock { margin: 6px 0; font-size: 56px; line-height: 64px; font-weight: 500; }
.clock.primary { color: var(--primary); }
.clock.warn { color: var(--warn); }
.clock.danger { color: var(--danger); }
.bar { height: 8px; border-radius: 99px; background: #eef0f6; overflow: hidden; margin: 12px 0; }
.bar span { display: block; height: 100%; background: var(--primary); }
.bar span.warn { background: var(--warn); }
.bar span.danger { background: var(--danger); }
.row, .chips { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
button { border: 1px solid var(--border); background: white; border-radius: 8px; padding: 7px 12px; cursor: pointer; }
button.primary { background: var(--primary); color: white; border-color: var(--primary); }
button:disabled { opacity: 0.45; cursor: default; }
h2 { font-size: 18px; margin: 22px 0 10px; }
.muted, .link { color: var(--muted); }
.link { border: 0; background: transparent; padding: 0; cursor: pointer; }
.custom input { width: 72px; border: 1px solid var(--border); border-radius: 8px; padding: 6px 8px; }
.todo-col {
  margin-top: 22px;
  background: white;
  border: 1px solid var(--border);
  border-radius: 16px;
  box-shadow: var(--shadow);
  display: flex;
  flex-direction: column;
  min-height: 0;
}
.todo-col header { display: flex; align-items: baseline; justify-content: space-between; gap: 12px; padding: 16px 16px 0; }
.todo-col h2 { margin: 0; }
.todos { list-style: none; padding: 0; margin: 8px 0 0; }
.todos li { display: flex; gap: 10px; align-items: center; padding: 10px 16px; border-bottom: 1px solid var(--border); }
.todos li:last-child { border-bottom: 0; }
.todos em { margin-left: auto; color: var(--muted); font-style: normal; font-size: 12px; }
.check { padding: 4px 8px; }
.err { color: var(--danger); }
@media (min-width: 900px) {
  .home {
    height: 100%;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(0, 1.45fr) minmax(260px, 0.9fr);
    gap: 16px;
    align-items: stretch;
  }
  .primary-col { min-width: 0; min-height: 0; overflow: auto; }
  .todo-col { margin-top: 0; height: 100%; overflow: hidden; }
  .todos { flex: 1; min-height: 0; overflow: auto; }
}
</style>

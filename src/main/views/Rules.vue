<script setup lang="ts">
import { onMounted, ref } from "vue";
import { api } from "../../shared/api";
import { useAppStore } from "../../stores/app";
import { actionLabel, formatClock } from "../../shared/types";
import type { PreviewDay, Rule } from "../../shared/types";

const store = useAppStore();
const rules = ref<Rule[]>([]);
const preview = ref<PreviewDay[]>([]);
const onceAt = ref("");
const message = ref("");

async function load() {
  rules.value = await api.rules();
  preview.value = await api.preview();
  await store.refresh();
}
onMounted(load);

const daily = (kind: string) => rules.value.find((r) => r.kind === "daily" && r.day_type === kind);

async function saveDaily(kind: "workday" | "restday", time: string, enabled: boolean) {
  const key = kind === "workday" ? "daily.workday" : "daily.restday";
  await api.setConfig({ [`${key}_time`]: time, [`${key}_enabled`]: enabled });
  message.value = "已保存";
  await load();
}
async function addOnce() {
  if (!onceAt.value) return;
  const at = new Date(onceAt.value).getTime();
  await api.scheduleOnce(at, undefined, "一次性定时");
  onceAt.value = "";
  await load();
}
async function remove(id: number) {
  await api.deleteRule(id);
  await load();
}
async function drill() {
  await api.setConfig({ "shutdown.dry_run": true });
  await api.startCountdown(1);
  message.value = "已用演习模式开始 1 分钟倒计时，用来检查提醒。";
  await load();
}
</script>

<template>
  <section>
    <h1>规则</h1>
    <p class="muted">判断依据：{{ store.config?.daily.judge_by === "next_day" ? "次日是否休息" : "当天是否休息" }} · 逻辑日分界 {{ store.config?.daily.day_rollover_time }}</p>
    <div class="grid">
      <article v-for="kind in ['workday', 'restday']" :key="kind">
        <header>
          <strong>{{ kind === "workday" ? "工作日" : "休息日" }}</strong>
          <span>{{ daily(kind)?.enabled ? "开" : "关" }}</span>
        </header>
        <p>{{ daily(kind)?.time_of_day ?? "--:--" }} · {{ actionLabel(daily(kind)?.action ?? "shutdown") }}</p>
        <label>时间 <input :value="daily(kind)?.time_of_day ?? '23:00'" type="time" @change="saveDaily(kind as 'workday' | 'restday', ($event.target as HTMLInputElement).value, daily(kind)?.enabled !== false)" /></label>
        <label class="switch"><input type="checkbox" :checked="daily(kind)?.enabled !== false" @change="saveDaily(kind as 'workday' | 'restday', daily(kind)?.time_of_day ?? '23:00', ($event.target as HTMLInputElement).checked)" /> 启用</label>
      </article>
    </div>
    <button @click="drill">测试一次（演习）</button>
    <p v-if="message" class="ok">{{ message }}</p>

    <h2>未来 7 天</h2>
    <ul>
      <li v-for="day in preview" :key="day.date">
        <span>{{ day.date }} · {{ day.day_type === "workday" ? "工作日" : "休息日" }}</span>
        <span>{{ day.fire_at_ms ? formatClock(day.fire_at_ms) : "不关机" }}{{ day.skipped ? " · 已跳过" : "" }}{{ day.enabled ? "" : " · 未启用" }}</span>
      </li>
    </ul>

    <h2>一次性</h2>
    <ul>
      <li v-for="rule in rules.filter(r => r.kind === 'once')" :key="rule.id">
        <span>{{ rule.target_at ? new Date(rule.target_at).toLocaleString() : "" }} · {{ actionLabel(rule.action) }} · {{ rule.status }}</span>
        <button @click="remove(rule.id)">删除</button>
      </li>
      <li v-if="!rules.some(r => r.kind === 'once')">还没有一次性计划。</li>
    </ul>
    <label>添加定时 <input v-model="onceAt" type="datetime-local" /> <button class="primary" @click="addOnce">添加</button></label>

    <h2>倒计时</h2>
    <p v-if="rules.some(r => r.kind === 'countdown' && r.status === 'pending')">进行中的倒计时会显示在首页。新的倒计时会覆盖旧的。</p>
    <p v-else>没有进行中的倒计时。</p>
  </section>
</template>

<style scoped>
h1 { margin-top: 0; }
.muted { color: var(--muted); }
.grid { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
article, ul { background: white; border: 1px solid var(--border); border-radius: 12px; }
article { padding: 14px; }
header { display: flex; justify-content: space-between; }
ul { list-style: none; padding: 0; }
li { display: flex; justify-content: space-between; gap: 8px; padding: 10px 12px; border-bottom: 1px solid var(--border); }
label { display: flex; gap: 8px; align-items: center; margin-top: 8px; }
button, input { border: 1px solid var(--border); border-radius: 8px; padding: 6px 10px; background: white; }
button.primary { background: var(--primary); color: white; border-color: var(--primary); }
.ok { color: var(--ok); }
</style>

<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { api } from "../../shared/api";
import type { Holiday } from "../../shared/types";

const year = ref(new Date().getFullYear());
const month = ref(new Date().getMonth());
const holidays = ref<Holiday[]>([]);
const overrides = ref<Array<{ date: string; day_type: string; note?: string }>>([]);
const status = ref("读取本地缓存");
const picked = ref("");
const note = ref("");

async function load() {
  holidays.value = await api.holidays(year.value);
  overrides.value = await api.overrides();
  try {
    const Database = (await import("@tauri-apps/plugin-sql")).default;
    const db = await Database.load("sqlite:yk-shutdown-assistant.db");
    const rows = await db.select<Holiday[]>("SELECT date, name, is_off_day, source FROM holidays WHERE year = $1 ORDER BY date", [year.value]);
    if (rows.length) holidays.value = rows.map((r) => ({ ...r, is_off_day: !!r.is_off_day }));
  } catch {
    // 只读插件不可用时仍使用 IPC 结果。
  }
}
onMounted(load);

const cells = computed(() => {
  const first = new Date(year.value, month.value, 1);
  const start = (first.getDay() + 6) % 7;
  const days = new Date(year.value, month.value + 1, 0).getDate();
  const out: Array<{ date: string; day: number; holiday?: Holiday; override?: { day_type: string; note?: string } } | null> = [];
  for (let i = 0; i < start; i++) out.push(null);
  for (let day = 1; day <= days; day++) {
    const date = `${year.value}-${String(month.value + 1).padStart(2, "0")}-${String(day).padStart(2, "0")}`;
    out.push({
      date,
      day,
      holiday: holidays.value.find((h) => h.date === date),
      override: overrides.value.find((o) => o.date === date),
    });
  }
  return out;
});

async function refresh() {
  status.value = "正在联网刷新…";
  status.value = await api.refreshHolidays();
  await load();
}
async function mark(dayType: string) {
  if (!picked.value) return;
  await api.setOverride(picked.value, dayType, note.value || undefined);
  note.value = "";
  await load();
}
async function clearMark() {
  if (!picked.value) return;
  await api.removeOverride(picked.value);
  await load();
}
function shift(delta: number) {
  const d = new Date(year.value, month.value + delta, 1);
  year.value = d.getFullYear();
  month.value = d.getMonth();
  load();
}
</script>

<template>
  <section>
    <header class="top">
      <h1>{{ year }} 年 {{ month + 1 }} 月</h1>
      <div>
        <button @click="shift(-1)">上个月</button>
        <button @click="shift(1)">下个月</button>
        <button class="primary" @click="refresh">立即刷新</button>
      </div>
    </header>
    <p class="muted">{{ status }}。放假用红色，调休上班用主题色，手动标记带圆点。颜色旁边都有文字。</p>
    <div class="week"><span v-for="name in ['一','二','三','四','五','六','日']" :key="name">{{ name }}</span></div>
    <div class="grid">
      <button v-for="(cell, i) in cells" :key="i" class="cell" :class="{ on: cell?.date === picked, off: cell?.holiday?.is_off_day, work: cell?.holiday && !cell.holiday.is_off_day }" :disabled="!cell" @click="cell && (picked = cell.date)">
        <template v-if="cell">
          <b>{{ cell.day }} <i v-if="cell.override" class="dot" /></b>
          <small v-if="cell.override">手动{{ cell.override.day_type === "workday" ? "工作日" : "休息日" }}</small>
          <small v-else-if="cell.holiday">{{ cell.holiday.is_off_day ? "放假" : "调休上班" }} {{ cell.holiday.name }}</small>
        </template>
      </button>
    </div>
    <form v-if="picked" class="panel" @submit.prevent>
      <strong>{{ picked }}</strong>
      <input v-model="note" placeholder="备注，例如公司团建调休" />
      <button type="button" @click="mark('workday')">标为工作日</button>
      <button type="button" @click="mark('restday')">标为休息日</button>
      <button type="button" @click="clearMark">移除标记</button>
    </form>
  </section>
</template>

<style scoped>
.top { display: flex; justify-content: space-between; align-items: center; }
h1 { margin: 0; }
.muted { color: var(--muted); }
.week, .grid { display: grid; grid-template-columns: repeat(7, 1fr); gap: 6px; }
.week { color: var(--muted); font-size: 12px; padding: 0 4px; }
.cell { min-height: 72px; text-align: left; border: 1px solid var(--border); background: white; border-radius: 10px; padding: 6px; }
.cell small { display: block; color: var(--muted); font-size: 11px; }
.cell.off { box-shadow: inset 3px 0 0 var(--danger); }
.cell.work { box-shadow: inset 3px 0 0 var(--primary); }
.cell.on { outline: 2px solid var(--primary); }
.dot { display: inline-block; width: 6px; height: 6px; border-radius: 99px; background: var(--pet); }
.panel { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; margin-top: 12px; }
button, input { border: 1px solid var(--border); background: white; border-radius: 8px; padding: 6px 10px; }
button.primary { background: var(--primary); color: white; border-color: var(--primary); }
</style>

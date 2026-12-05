<script setup lang="ts">
import { computed, nextTick, onMounted, ref } from "vue";
import { save, open } from "@tauri-apps/plugin-dialog";
import { api, readKey } from "../../shared/api";
import { useAppStore } from "../../stores/app";
import type { FieldSpec } from "../../shared/types";

const store = useAppStore();
const schema = ref<FieldSpec[]>([]);
const group = ref("shutdown");
const error = ref("");
const supported = ref<string[]>([]);
const info = ref("");
const scroller = ref<HTMLElement | null>(null);
let spyLocked = false;

onMounted(async () => {
  schema.value = await api.schema();
  supported.value = await api.supported();
  const app = await api.info();
  info.value = `版本 ${app.version} · 数据目录 ${app.data_dir}${app.wayland ? " · 当前是 Wayland，桌宠和全局快捷键可能受限" : ""}`;
  await nextTick();
  onScroll();
});

const groups = computed(() => {
  const seen: Array<{ id: string; label: string }> = [];
  for (const field of schema.value) {
    if (!seen.some((g) => g.id === field.group)) seen.push({ id: field.group, label: field.group_label });
  }
  return seen;
});

function fieldsOf(id: string) {
  return schema.value.filter((field) => field.group === id);
}

function valueOf(field: FieldSpec) {
  if (!store.config) return undefined;
  return readKey(store.config, field.key);
}

async function commit(key: string, value: unknown) {
  error.value = "";
  try {
    store.config = await api.setConfig({ [key]: value });
  } catch (err) {
    error.value = String(err);
  }
}

async function reset(id: string) {
  error.value = "";
  try {
    store.config = await api.resetConfig(id);
  } catch (err) {
    error.value = String(err);
  }
}

async function doExport() {
  const path = await save({ defaultPath: "yk-shutdown-assistant-config.json", filters: [{ name: "JSON", extensions: ["json"] }] });
  if (typeof path === "string") await api.exportConfig(path);
}
async function doImport() {
  const path = await open({ filters: [{ name: "JSON", extensions: ["json"] }] });
  if (typeof path === "string") store.config = await api.importConfig(path);
}
async function test(action: string) {
  const report = await api.testPower(action);
  error.value = `${report.result}：${report.detail}`;
}

function optionLabel(option: string) {
  const map: Record<string, string> = {
    shutdown: "关机", restart: "重启", sleep: "睡眠", hibernate: "休眠", logout: "注销", inherit: "跟随默认",
    toast: "轻通知", popup: "弹窗", system: "跟随系统", light: "浅色", dark: "深色",
    "zh-CN": "简体中文", "en-US": "English", today: "当天", next_day: "次日",
    both: "通知和桌宠", pet: "只在桌宠", minimize: "最小化到托盘", quit: "退出", ask: "询问",
    "24h": "24 小时", "12h": "12 小时", mon: "周一", sun: "周日",
    quiet: "安静", normal: "正常", lively: "话多", radial: "环形菜单", main: "打开主窗口", none: "无",
    due: "按截止时间", created: "按创建时间", manual: "手动", digest: "汇总", ignore: "忽略",
    stable: "稳定", beta: "测试", info: "信息", warn: "警告", error: "错误", debug: "调试",
    top_left: "左上", top_right: "右上", bottom_left: "左下", bottom_right: "右下", center: "居中",
    small: "小", medium: "中", large: "大",
  };
  return map[option] ?? option;
}
function hiddenAction(option: string) {
  return ["shutdown", "restart", "sleep", "hibernate", "logout"].includes(option) && option !== "inherit" && !supported.value.includes(option);
}

function sectionTop(id: string) {
  const root = scroller.value;
  const el = document.getElementById(`settings-${id}`);
  if (!root || !el) return 0;
  return el.getBoundingClientRect().top - root.getBoundingClientRect().top + root.scrollTop;
}

function scrollToGroup(id: string) {
  const root = scroller.value;
  if (!root) return;
  group.value = id;
  spyLocked = true;
  root.scrollTo({ top: sectionTop(id), behavior: "smooth" });
  window.setTimeout(() => {
    spyLocked = false;
    onScroll();
  }, 450);
}

function onScroll() {
  const root = scroller.value;
  if (!root || spyLocked || !groups.value.length) return;
  const nearBottom = root.scrollTop + root.clientHeight >= root.scrollHeight - 8;
  if (nearBottom) {
    group.value = groups.value[groups.value.length - 1].id;
    return;
  }
  let current = groups.value[0].id;
  const marker = root.scrollTop + 12;
  for (const item of groups.value) {
    if (sectionTop(item.id) <= marker) current = item.id;
  }
  group.value = current;
}
</script>

<template>
  <section class="settings">
    <header>
      <h1>设置</h1>
      <p class="muted">{{ info }} 修改会立刻保存。</p>
      <p v-if="error" class="err">{{ error }}</p>
    </header>
    <div class="body">
      <nav aria-label="设置分组">
        <button v-for="item in groups" :key="item.id" :class="{ on: group === item.id }" @click="scrollToGroup(item.id)">{{ item.label }}</button>
      </nav>
      <div ref="scroller" class="sections" @scroll="onScroll">
        <section v-for="item in groups" :id="`settings-${item.id}`" :key="item.id">
          <h2>{{ item.label }}</h2>
          <article v-for="field in fieldsOf(item.id)" :key="field.key">
            <div>
              <strong>{{ field.label }}</strong>
              <small>{{ field.help }}</small>
              <small class="key">{{ field.key }}</small>
            </div>
            <div class="ctrl">
              <input v-if="field.kind === 'bool'" type="checkbox" :checked="valueOf(field) === true" @change="commit(field.key, ($event.target as HTMLInputElement).checked)" />
              <input v-else-if="field.kind === 'int' || field.kind === 'float'" :value="valueOf(field) as number" type="number" :min="field.min ?? undefined" :max="field.max ?? undefined" :step="field.kind === 'float' ? 0.1 : 1" @change="commit(field.key, Number(($event.target as HTMLInputElement).value))" />
              <input v-else-if="field.kind === 'time'" type="time" :value="String(valueOf(field) ?? '')" @change="commit(field.key, ($event.target as HTMLInputElement).value)" />
              <input v-else-if="field.kind === 'color'" type="color" :value="String(valueOf(field) ?? '#4F5BD5')" @change="commit(field.key, ($event.target as HTMLInputElement).value)" />
              <input v-else-if="field.kind === 'string'" :value="String(valueOf(field) ?? '')" @change="commit(field.key, ($event.target as HTMLInputElement).value)" />
              <select v-else-if="field.kind === 'enum'" :value="String(valueOf(field) ?? '')" @change="commit(field.key, ($event.target as HTMLSelectElement).value)">
                <option v-for="option in field.options" :key="option" :value="option" :disabled="hiddenAction(option)">{{ optionLabel(option) }}</option>
              </select>
              <input v-else-if="field.kind === 'ints'" :value="((valueOf(field) as number[]) || []).join(',')" @change="commit(field.key, ($event.target as HTMLInputElement).value.split(',').map(s => Number(s.trim())).filter(n => !Number.isNaN(n)))" />
              <span v-else-if="field.kind === 'position'">{{ valueOf(field) ? "已记住位置" : "主屏右下角" }} <button @click="commit(field.key, null)">清除</button></span>
            </div>
          </article>
          <div class="ops">
            <button @click="reset(item.id)">恢复本组默认</button>
            <template v-if="item.id === 'shutdown'">
              <button v-for="action in supported" :key="action" @click="test(action)">测试{{ optionLabel(action) }}</button>
            </template>
            <template v-if="item.id === 'data'">
              <button @click="doExport">导出配置</button>
              <button @click="doImport">导入配置</button>
              <button @click="reset('all')">全部恢复默认</button>
              <button @click="api.clearHolidays()">清空节假日缓存</button>
              <button @click="api.clearHistory()">清空历史</button>
              <button @click="api.openData()">打开数据目录</button>
            </template>
          </div>
        </section>
      </div>
    </div>
  </section>
</template>

<style scoped>
.settings {
  height: 100%;
  min-height: 0;
  display: flex;
  flex-direction: column;
  box-sizing: border-box;
}
header { flex: none; }
h1 { margin: 0 0 6px; }
h2 { margin: 0 0 4px; font-size: 18px; }
.muted, small { color: var(--muted); }
.muted { margin: 0 0 8px; }
.body {
  flex: 1;
  min-height: 0;
  display: grid;
  grid-template-columns: 168px minmax(0, 1fr);
  gap: 16px;
}
nav {
  align-self: stretch;
  overflow: auto;
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding-bottom: 12px;
}
.sections {
  overflow: auto;
  min-height: 0;
  padding-right: 4px;
}
.sections > section { scroll-margin-top: 8px; padding-bottom: 28px; }
nav button, .ops button, article button {
  text-align: left;
  border: 0;
  background: transparent;
  border-radius: 8px;
  padding: 8px 10px;
  cursor: pointer;
}
nav button.on { background: #eef0ff; color: var(--primary); font-weight: 600; }
article { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 12px; align-items: center; padding: 12px 0; border-bottom: 1px solid var(--border); }
article strong, article small { display: block; }
.key { font-size: 11px; }
.ctrl input, .ctrl select { border: 1px solid var(--border); border-radius: 8px; padding: 6px 8px; background: white; min-width: 140px; max-width: 100%; }
.err { color: var(--danger); margin: 0 0 8px; }
.ops { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 16px; }
.ops button { border: 1px solid var(--border); background: white; }
@media (max-width: 820px) {
  .body { grid-template-columns: 1fr; grid-template-rows: auto minmax(0, 1fr); }
  nav { flex-direction: row; overflow-x: auto; align-self: stretch; padding-bottom: 0; }
  nav button { white-space: nowrap; }
}
</style>

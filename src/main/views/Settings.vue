<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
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

onMounted(async () => {
  schema.value = await api.schema();
  supported.value = await api.supported();
  const app = await api.info();
  info.value = `版本 ${app.version} · 数据目录 ${app.data_dir}${app.wayland ? " · 当前是 Wayland，桌宠和全局快捷键可能受限" : ""}`;
});

const groups = computed(() => {
  const seen: Array<{ id: string; label: string }> = [];
  for (const field of schema.value) {
    if (!seen.some((g) => g.id === field.group)) seen.push({ id: field.group, label: field.group_label });
  }
  return seen;
});
const fields = computed(() => schema.value.filter((f) => f.group === group.value));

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
async function reset() {
  store.config = await api.resetConfig(group.value);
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
</script>

<template>
  <section>
    <h1>设置</h1>
    <p class="muted">{{ info }} 修改会立刻保存。</p>
    <div class="layout">
      <aside>
        <button v-for="item in groups" :key="item.id" :class="{ on: group === item.id }" @click="group = item.id">{{ item.label }}</button>
      </aside>
      <div>
        <p v-if="error" class="err">{{ error }}</p>
        <article v-for="field in fields" :key="field.key">
          <div>
            <strong>{{ field.label }}</strong>
            <small>{{ field.help }}</small>
            <small class="key">{{ field.key }}</small>
          </div>
          <div class="ctrl">
            <input v-if="field.kind === 'bool'" type="checkbox" :checked="valueOf(field) === true" @change="commit(field.key, ($event.target as HTMLInputElement).checked)" />
            <input v-else-if="field.kind === 'int' || field.kind === 'float'" :value="valueOf(field) as number" type="number" :min="field.min ?? undefined" :max="field.max ?? undefined" :step="field.kind === 'float' ? 0.1 : 1" @change="commit(field.key, field.kind === 'float' ? Number(($event.target as HTMLInputElement).value) : Number(($event.target as HTMLInputElement).value))" />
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
          <button @click="reset">恢复本组默认</button>
          <template v-if="group === 'shutdown'">
            <button v-for="action in supported" :key="action" @click="test(action)">测试{{ optionLabel(action) }}</button>
          </template>
          <template v-if="group === 'data'">
            <button @click="doExport">导出配置</button>
            <button @click="doImport">导入配置</button>
            <button @click="api.resetConfig('all').then(c => store.config = c)">全部恢复默认</button>
            <button @click="api.clearHolidays()">清空节假日缓存</button>
            <button @click="api.clearHistory()">清空历史</button>
            <button @click="api.openData()">打开数据目录</button>
          </template>
        </div>
      </div>
    </div>
  </section>
</template>

<style scoped>
h1 { margin-top: 0; }
.muted, small { color: var(--muted); }
.layout { display: grid; grid-template-columns: 160px 1fr; gap: 16px; }
aside { display: flex; flex-direction: column; gap: 4px; }
aside button, .ops button, article button { text-align: left; border: 0; background: transparent; border-radius: 8px; padding: 8px 10px; cursor: pointer; }
aside button.on { background: #eef0ff; color: var(--primary); font-weight: 600; }
article { display: grid; grid-template-columns: 1fr auto; gap: 12px; align-items: center; padding: 12px 0; border-bottom: 1px solid var(--border); }
article strong, article small { display: block; }
.key { font-size: 11px; }
.ctrl input, .ctrl select { border: 1px solid var(--border); border-radius: 8px; padding: 6px 8px; background: white; min-width: 140px; }
.err { color: var(--danger); }
.ops { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 16px; }
.ops button { border: 1px solid var(--border); background: white; }
</style>

<script setup lang="ts">
import { computed, nextTick, onMounted, ref } from "vue";
import { save, open } from "@tauri-apps/plugin-dialog";
import { Info } from "lucide-vue-next";
import { api, readKey } from "../../shared/api";
import { useAppStore } from "../../stores/app";
import type { AppConfig, FieldSpec } from "../../shared/types";
import { BUILTIN_SKINS, WARNING_SOUNDS } from "../../shared/skins";

const store = useAppStore();
const schema = ref<FieldSpec[]>([]);
const group = ref("shutdown");
const error = ref("");
const supported = ref<string[]>([]);
const version = ref("");
const dataDir = ref("");
const wayland = ref(false);
const infoOpen = ref(false);
const copied = ref(false);
const scroller = ref<HTMLElement | null>(null);
const pathField = ref<HTMLInputElement | null>(null);
const fullscreenOk = ref(true);
let spyLocked = false;

onMounted(async () => {
  try {
    schema.value = await api.schema();
    supported.value = await api.supported();
    const app = await api.info();
    version.value = app.version;
    dataDir.value = app.data_dir;
    wayland.value = app.wayland;
    fullscreenOk.value = app.fullscreen_supported !== false;
    await nextTick();
    onScroll();
  } catch {
    schema.value = previewSchema();
    fullscreenOk.value = true;
    version.value = "预览";
    if (!store.config) store.config = previewConfig();
    await nextTick();
    group.value = "pet";
    if (scroller.value) scroller.value.scrollTop = sectionTop("pet");
  }
});

function previewSchema(): FieldSpec[] {
  const row = (group: string, group_label: string, key: string, label: string, help: string, kind: string, options: string[] = []): FieldSpec => ({
    group, group_label, key, label, help, kind, options,
  });
  return [
    row("shutdown", "关机行为", "shutdown.dry_run", "演习模式", "走完整流程，但不执行电源命令", "bool"),
    row("warning", "提醒样式", "warning.sound_enabled", "提醒声音", "播放提醒音效", "bool"),
    row("warning", "提醒样式", "warning.sound_id", "音效", "chime 轻柔提示，warn-1min 最后一分钟", "string"),
    row("warning", "提醒样式", "warning.sound_volume", "提醒音量", "0–100", "int"),
    row("daily", "每日定时", "daily.workday_time", "工作日时间", "工作日关机时间", "time"),
    row("countdown", "倒计时", "countdown.default_minutes", "默认自定义时长", "自定义输入框的默认分钟数", "int"),
    row("todo", "待办", "todo.list_in_warning", "关机提醒中列出", "关机提醒里显示未完成待办", "bool"),
    row("pet", "桌宠", "pet.enabled", "启用桌宠", "总开关", "bool"),
    row("pet", "桌宠", "pet.skin", "角色", "晚晚、小狐狸、小企鹅或困困云", "string"),
    row("pet", "桌宠", "pet.scale", "大小", "0.5–2.0", "float"),
    row("pet", "桌宠", "pet.sound_enabled", "宠物音效", "点击、落地等音效", "bool"),
    row("pet", "桌宠", "pet.hide_on_fullscreen", "全屏时隐藏", "检测到全屏应用时藏起来", "bool"),
    row("general", "通用", "general.theme", "主题", "浅色、深色或跟随系统", "enum", ["system", "light", "dark"]),
    row("data", "数据", "data.history_keep_days", "历史保留天数", "关机记录保留多久", "int"),
  ];
}
function previewConfig(): AppConfig {
  return {
    shutdown: { dry_run: true },
    warning: { sound_enabled: true, sound_id: "chime", sound_volume: 60 },
    daily: { workday_time: "23:00" },
    countdown: { default_minutes: 60 },
    todo: { list_in_warning: true },
    pet: { enabled: true, skin: "kitten", scale: 1, sound_enabled: true, hide_on_fullscreen: true },
    general: { theme: "system", onboarding_done: true },
    data: { history_keep_days: 90 },
  };
}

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

function showInfo() {
  infoOpen.value = true;
}

function hideInfoSoon(ev: MouseEvent | FocusEvent) {
  const wrap = ev.currentTarget as HTMLElement | null;
  window.setTimeout(() => {
    const active = document.activeElement;
    if (!wrap) return;
    if (wrap.matches(":hover") || (active && wrap.contains(active))) return;
    infoOpen.value = false;
    copied.value = false;
  }, 140);
}

async function copyPath() {
  if (!dataDir.value) return;
  try {
    await navigator.clipboard.writeText(dataDir.value);
  } catch {
    pathField.value?.focus();
    pathField.value?.select();
    document.execCommand("copy");
  }
  copied.value = true;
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
      <h1>
        设置
        <span class="info-wrap" @mouseenter="showInfo" @mouseleave="hideInfoSoon" @focusin="showInfo" @focusout="hideInfoSoon">
          <button
            type="button"
            class="info-btn"
            aria-label="版本与数据目录"
            :aria-expanded="infoOpen"
            aria-controls="settings-info"
            @keydown.esc.prevent="infoOpen = false"
          >
            <Info :size="14" />
          </button>
          <div v-if="infoOpen" id="settings-info" class="info-pop" role="dialog" aria-label="版本与数据目录" @keydown.esc.prevent="infoOpen = false">
            <p><span>版本</span> {{ version || "—" }}</p>
            <p>修改会立刻保存。</p>
            <p v-if="wayland">当前是 Wayland，桌宠和全局快捷键可能受限。</p>
            <p class="path-label">数据目录</p>
            <div class="path-row">
              <input ref="pathField" readonly :value="dataDir" aria-label="数据目录路径" @focus="pathField?.select()" />
              <button type="button" @click="copyPath">{{ copied ? "已复制" : "复制" }}</button>
              <button type="button" @click="api.openData()">打开</button>
            </div>
          </div>
        </span>
      </h1>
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
              <small v-if="field.key === 'pet.hide_on_fullscreen' && !fullscreenOk">当前会话检测不到全屏（例如纯 Wayland），这项先不起作用。</small>
              <small class="key">{{ field.key }}</small>
            </div>
            <div class="ctrl">
              <input v-if="field.kind === 'bool'" type="checkbox" :checked="valueOf(field) === true" :disabled="field.key === 'pet.hide_on_fullscreen' && !fullscreenOk" @change="commit(field.key, ($event.target as HTMLInputElement).checked)" />
              <input v-else-if="field.kind === 'int' || field.kind === 'float'" :value="valueOf(field) as number" type="number" :min="field.min ?? undefined" :max="field.max ?? undefined" :step="field.kind === 'float' ? 0.1 : 1" @change="commit(field.key, Number(($event.target as HTMLInputElement).value))" />
              <input v-else-if="field.kind === 'time'" type="time" :value="String(valueOf(field) ?? '')" @change="commit(field.key, ($event.target as HTMLInputElement).value)" />
              <input v-else-if="field.kind === 'color'" type="color" :value="String(valueOf(field) ?? '#4F5BD5')" @change="commit(field.key, ($event.target as HTMLInputElement).value)" />
              <div v-else-if="field.key === 'pet.skin'" class="skins">
                <button v-for="skin in BUILTIN_SKINS" :key="skin.id" type="button" :class="{ on: valueOf(field) === skin.id }" @click="commit(field.key, skin.id)">
                  <img :src="`/skins/${skin.id}/preview.png`" :alt="skin.name" />
                  <span>{{ skin.name }}</span>
                </button>
              </div>
              <select v-else-if="field.key === 'warning.sound_id'" :value="String(valueOf(field) ?? 'chime')" @change="commit(field.key, ($event.target as HTMLSelectElement).value)">
                <option v-for="sound in WARNING_SOUNDS" :key="sound.id" :value="sound.id">{{ sound.label }}</option>
                <option v-if="!WARNING_SOUNDS.some((sound) => sound.id === valueOf(field))" :value="String(valueOf(field) ?? '')">{{ valueOf(field) }}</option>
              </select>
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
h1 { margin: 0 0 10px; display: flex; align-items: center; gap: 8px; }
.info-wrap { position: relative; display: inline-flex; font-weight: 400; }
.info-wrap::after { content: ""; position: absolute; left: 0; top: 100%; width: 220px; height: 12px; }
.info-btn {
  width: 22px;
  height: 22px;
  padding: 0;
  border-radius: 999px;
  border: 1px solid var(--border);
  background: white;
  color: var(--muted);
  display: grid;
  place-items: center;
  cursor: pointer;
}
.info-btn:hover, .info-btn:focus-visible { color: var(--primary); border-color: var(--primary); outline: 2px solid #eef0ff; }
.info-pop {
  position: absolute;
  top: calc(100% + 8px);
  left: 0;
  z-index: 20;
  width: 340px;
  max-width: min(340px, 68vw);
  padding: 12px 14px;
  background: white;
  border: 1px solid var(--border);
  border-radius: 12px;
  box-shadow: var(--shadow);
  font-size: 13px;
  line-height: 20px;
  color: var(--text);
}
.info-pop p { margin: 0 0 6px; }
.info-pop span, .path-label { color: var(--muted); margin-right: 6px; }
.path-label { display: block; margin: 8px 0 4px; }
.path-row { display: flex; gap: 6px; align-items: center; }
.path-row input {
  flex: 1;
  min-width: 0;
  border: 1px solid var(--border);
  border-radius: 8px;
  padding: 6px 8px;
  font-size: 12px;
  background: var(--bg);
  user-select: text;
}
.path-row button { border: 1px solid var(--border); background: white; border-radius: 8px; padding: 6px 8px; cursor: pointer; white-space: nowrap; }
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
.ctrl .skins { display: flex; flex-wrap: wrap; gap: 8px; justify-content: flex-end; }
.ctrl .skins button { display: flex; flex-direction: column; align-items: center; gap: 2px; min-width: 72px; text-align: center; border: 1px solid var(--border); background: white; border-radius: 12px; padding: 4px 6px 6px; }
.ctrl .skins button.on { border-color: var(--primary); background: #eef0ff; color: var(--primary); font-weight: 600; }
.ctrl .skins img { width: 64px; height: 64px; object-fit: contain; }
@media (max-width: 820px) {
  .body { grid-template-columns: 1fr; grid-template-rows: auto minmax(0, 1fr); }
  nav { flex-direction: row; overflow-x: auto; align-self: stretch; padding-bottom: 0; }
  nav button { white-space: nowrap; }
}
</style>

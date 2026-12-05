<script setup lang="ts">
import { onMounted } from "vue";
import { useRoute, useRouter } from "vue-router";
import { NConfigProvider, NLayout, NLayoutSider, NLayoutContent, zhCN, dateZhCN } from "naive-ui";
import { CalendarDays, Cat, LayoutDashboard, ListTodo, Settings, Timer } from "lucide-vue-next";
import { useAppStore } from "./stores/app";

const store = useAppStore();
const route = useRoute();
const router = useRouter();

const themeOverrides = {
  common: {
    primaryColor: "#4F5BD5",
    primaryColorHover: "#7C86FF",
    primaryColorPressed: "#3E49B8",
    borderRadius: "8px",
    fontFamily: '"Noto Sans CJK SC", "PingFang SC", "Microsoft YaHei UI", sans-serif',
  },
};

const nav = [
  { to: "/", label: "首页", icon: LayoutDashboard },
  { to: "/rules", label: "规则", icon: Timer },
  { to: "/todos", label: "待办", icon: ListTodo },
  { to: "/calendar", label: "日历", icon: CalendarDays },
  { to: "/settings", label: "设置", icon: Settings },
];

onMounted(() => store.boot().catch((err) => console.error(err)));

function finishOnboarding() {
  store.config && apiSet();
}
async function apiSet() {
  const { api } = await import("./shared/api");
  await api.setConfig({ "general.onboarding_done": true });
  store.config = await api.config();
}
</script>

<template>
  <n-config-provider :theme-overrides="themeOverrides" :locale="zhCN" :date-locale="dateZhCN">
    <n-layout has-sider class="shell">
      <n-layout-sider :width="196" bordered content-style="display:flex;flex-direction:column;height:100%;overflow:auto;padding:16px 12px;background:#fff;box-sizing:border-box;">
        <div class="brand">
          <span class="mark"><Cat :size="18" /></span>
          <div>
            <strong>关机助手</strong>
            <small v-if="store.dashboard?.dry_run">演习模式</small>
            <small v-else>会真正关机</small>
          </div>
        </div>
        <button v-for="item in nav" :key="item.to" class="nav" :class="{ on: route.path === item.to }" @click="router.push(item.to)">
          <component :is="item.icon" :size="16" />
          {{ item.label }}
        </button>
        <div class="grow" />
        <p class="foot">{{ store.notice || "关闭窗口会留在托盘" }}</p>
      </n-layout-sider>
      <n-layout-content content-style="height:100%;overflow:auto;padding:22px 26px 28px;background:var(--bg);box-sizing:border-box;">
        <router-view />
      </n-layout-content>
    </n-layout>
    <div v-if="store.config && store.config.general.onboarding_done === false" class="mask">
      <div class="card">
        <h2>你好，我是晚晚</h2>
        <p>以后由我提醒你该休息。工作日默认 23:00 关机，休息日 01:00。开发版默认是演习模式，不会真的关机。</p>
        <button class="primary" @click="finishOnboarding">开始使用</button>
      </div>
    </div>
  </n-config-provider>
</template>

<style scoped>
.shell { height: 100vh; overflow: hidden; }
.brand { display: flex; gap: 10px; align-items: center; margin: 4px 8px 18px; }
.brand strong { display: block; font-size: 16px; }
.brand small { color: var(--primary); font-size: 12px; }
.mark { width: 34px; height: 34px; border-radius: 10px; background: #4f5bd5; color: white; display: grid; place-items: center; }
.nav { display: flex; gap: 8px; align-items: center; border: 0; background: transparent; color: var(--text); border-radius: 8px; padding: 9px 10px; text-align: left; cursor: pointer; }
.nav.on { background: #eef0ff; color: var(--primary); font-weight: 600; }
.grow { flex: 1; }
.foot { color: var(--muted); font-size: 12px; margin: 8px; }
.mask { position: fixed; inset: 0; background: rgba(18, 20, 31, 0.35); display: grid; place-items: center; }
.card { width: 420px; background: white; border-radius: 16px; padding: 22px; box-shadow: var(--shadow); }
.primary { background: var(--primary); color: white; border: 0; border-radius: 8px; padding: 8px 14px; cursor: pointer; }
</style>

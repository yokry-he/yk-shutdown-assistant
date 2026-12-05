import { defineStore } from "pinia";
import { listen } from "@tauri-apps/api/event";
import { api } from "../shared/api";
import { playSound } from "../shared/audio";
import type { AppConfig, Dashboard, Todo } from "../shared/types";

export const useAppStore = defineStore("app", {
  state: () => ({
    dashboard: null as Dashboard | null,
    config: null as AppConfig | null,
    todos: [] as Todo[],
    now: Date.now(),
    ready: false,
    notice: "",
  }),
  getters: {
    remainSec(state): number {
      const plan = state.dashboard?.next;
      if (!plan) return 0;
      return Math.max(0, Math.floor((plan.fire_at_ms - state.now) / 1000));
    },
  },
  actions: {
    async boot() {
      this.config = await api.config();
      await this.refresh();
      this.todos = await api.todos();
      this.ready = true;
      window.setInterval(() => {
        this.now = Date.now();
      }, 250);
      await listen("schedule://next-changed", () => this.refresh());
      await listen("config://changed", async () => {
        this.config = await api.config();
        this.notice = "已保存";
        window.setTimeout(() => (this.notice = ""), 1600);
      });
      await listen("todo://changed", async () => {
        this.todos = await api.todos();
        await this.refresh();
      });
      await listen("shutdown://error", (e) => {
        const detail = (e.payload as { detail?: string })?.detail ?? "电源命令失败";
        this.notice = detail;
      });
      await listen("app://navigate", (e) => {
        if (e.payload === "settings") location.hash = "#/settings";
        if (e.payload === "todos") location.hash = "#/todos";
      });
      await listen("app://focus-main", () => this.refresh());
      await listen("todo://due", () => {
        const cfg = this.config;
        if (!cfg) return;
        const petPlays = cfg.pet.enabled === true && cfg.pet.sound_enabled !== false;
        if (petPlays) return;
        playSound("todo-ding", Number(cfg.warning.sound_volume ?? 60), cfg.warning.sound_enabled !== false);
      });
      await listen("shutdown://executing", () => {
        const cfg = this.config;
        if (!cfg || cfg.pet.enabled === true) return;
        playSound("goodbye", Number(cfg.warning.sound_volume ?? 60), cfg.warning.sound_enabled !== false);
      });
      await listen("shutdown://error", () => {
        const cfg = this.config;
        if (!cfg) return;
        playSound("error", Number(cfg.warning.sound_volume ?? 60), cfg.warning.sound_enabled !== false);
      });
    },
    async refresh() {
      this.dashboard = await api.dashboard();
    },
  },
});

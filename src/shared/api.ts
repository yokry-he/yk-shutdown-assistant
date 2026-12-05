import { invoke } from "@tauri-apps/api/core";
import type { AppConfig, Dashboard, FieldSpec, Holiday, PreviewDay, Rule, Todo } from "./types";

export const api = {
  dashboard: () => invoke<Dashboard>("get_dashboard"),
  startCountdown: (minutes: number, action?: string) => invoke<number>("start_countdown", { minutes, action }),
  scheduleOnce: (atMs: number, action?: string, name?: string) =>
    invoke<number>("schedule_once", { body: { at_ms: atMs, action, name } }),
  cancelPlan: () => invoke<void>("cancel_plan", { current: true }),
  snooze: (minutes?: number) => invoke<number>("snooze_shutdown", { minutes }),
  shutdownNow: (action?: string) => invoke<void>("shutdown_now", { action }),
  rules: () => invoke<Rule[]>("list_rules"),
  deleteRule: (id: number) => invoke<void>("delete_rule", { id }),
  toggleRule: (id: number, enabled: boolean) => invoke<void>("toggle_rule", { id, enabled }),
  todos: () => invoke<Todo[]>("list_todos"),
  upsertTodo: (body: Record<string, unknown>) => invoke<Todo>("upsert_todo", { body }),
  deleteTodo: (id: number) => invoke<void>("delete_todo", { id }),
  completeTodo: (id: number) => invoke<Todo>("complete_todo", { id }),
  snoozeTodo: (id: number, minutes?: number) => invoke<Todo>("snooze_todo", { id, minutes }),
  config: () => invoke<AppConfig>("get_config"),
  schema: () => invoke<FieldSpec[]>("get_config_schema"),
  setConfig: (values: Record<string, unknown>) => invoke<AppConfig>("set_config", { body: { values } }),
  resetConfig: (group: string) => invoke<AppConfig>("reset_config", { group }),
  exportConfig: (path: string) => invoke<void>("export_config", { path }),
  importConfig: (path: string) => invoke<AppConfig>("import_config", { path }),
  holidays: (year: number) => invoke<Holiday[]>("get_holidays", { year }),
  refreshHolidays: () => invoke<string>("refresh_holidays"),
  setOverride: (date: string, dayType: string, note?: string) =>
    invoke<void>("set_day_override", { date, dayType: dayType, day_type: dayType, note }),
  removeOverride: (date: string) => invoke<void>("remove_day_override", { date }),
  overrides: () => invoke<Array<{ date: string; day_type: string; note?: string }>>("list_overrides"),
  preview: () => invoke<PreviewDay[]>("preview_week"),
  petEnabled: (enabled: boolean) => invoke<void>("pet_set_enabled", { enabled }),
  ignoreCursor: (ignore: boolean) => invoke<void>("pet_set_ignore_cursor", { ignore }),
  savePetPos: (x: number, y: number, monitor?: string) => invoke<void>("pet_save_position", { pos: { x, y, monitor } }),
  testPower: (action: string) => invoke<{ result: string; detail: string; command: string }>("test_power_action", { action }),
  supported: () => invoke<string[]>("supported_actions"),
  openData: () => invoke<void>("open_data_dir"),
  overlayTodos: () => invoke<Array<{ id: number; title: string; due_ms?: number | null; status: string }>>("overlay_todos"),
  overlayAppearance: () =>
    invoke<{ enabled: boolean; opacity: number; font_size: number; locked: boolean; show_completed: boolean; max_items: number }>(
      "overlay_appearance",
    ),
  saveOverlayBounds: (x: number, y: number, width: number, height: number) =>
    invoke<void>("overlay_save_bounds", { bounds: { x, y, width, height } }),
  showTodos: () => invoke<void>("show_todos"),
  info: () => invoke<{ version: string; data_dir: string; wayland: boolean; dry_run_default_in_dev: boolean; fullscreen_supported?: boolean }>("get_app_info"),
  warningState: () => invoke<Record<string, unknown>>("get_warning_state"),
  focusMain: () => invoke<void>("focus_main"),
  quit: () => invoke<void>("quit_app"),
  clearHolidays: () => invoke<void>("clear_holiday_cache"),
  clearHistory: () => invoke<void>("clear_history"),
  skipTonight: () => invoke<void>("skip_tonight"),
};

export function readKey(cfg: AppConfig, key: string): unknown {
  const [group, field] = key.split(".");
  const bag = (cfg as unknown as Record<string, Record<string, unknown>>)[group];
  return bag ? bag[field] : undefined;
}

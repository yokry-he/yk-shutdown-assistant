export interface LivePlan {
  rule_id: number;
  kind: string;
  name: string;
  action: string;
  origin: string;
  fire_at_ms: number;
  logical_date?: string | null;
  warn_offsets_sec: number[];
  wake_grace: boolean;
  snooze_used: number;
  snooze_left: number;
}

export interface DayInfo {
  date: string;
  day_type: string;
  source: string;
  name?: string | null;
  label: string;
}

export interface Dashboard {
  next: LivePlan | null;
  remain_sec: number;
  day: DayInfo;
  dry_run: boolean;
  phase: string;
  last_error?: string | null;
  open_todos: number;
  done_todos: number;
  quick_minutes: number[];
  snooze_minutes: number;
}

export interface Rule {
  id: number;
  kind: string;
  name: string;
  day_type?: string | null;
  time_of_day?: string | null;
  target_at?: number | null;
  duration_sec?: number | null;
  action: string;
  enabled: boolean;
  status: string;
  snooze_used: number;
  snoozed_to?: number | null;
  last_fired_on?: string | null;
  skip_date?: string | null;
}

export interface Todo {
  id: number;
  title: string;
  note?: string | null;
  due_at?: number | null;
  remind_before_min: number;
  repeat_kind: string;
  repeat_weekdays: number;
  repeat_until?: string | null;
  priority: number;
  status: string;
  next_fire_at?: number | null;
  snooze_used: number;
  list_in_warning: boolean;
}

export interface FieldSpec {
  key: string;
  group: string;
  group_label: string;
  label: string;
  help: string;
  kind: string;
  min?: number | null;
  max?: number | null;
  min_items?: number | null;
  max_items?: number | null;
  options: string[];
}

export interface Holiday {
  date: string;
  name: string;
  is_off_day: boolean;
  source: string;
}

export interface PreviewDay {
  date: string;
  day_type: string;
  fire_at_ms?: number | null;
  skipped: boolean;
  enabled: boolean;
}

export interface AppConfig {
  shutdown: Record<string, unknown>;
  warning: Record<string, unknown>;
  daily: Record<string, unknown>;
  countdown: Record<string, unknown>;
  todo: Record<string, unknown>;
  pet: Record<string, unknown>;
  general: Record<string, unknown>;
  data: Record<string, unknown>;
}

export const ACTION_LABEL: Record<string, string> = {
  shutdown: "关机",
  restart: "重启",
  sleep: "睡眠",
  hibernate: "休眠",
  logout: "注销",
  inherit: "跟随默认",
};

export function actionLabel(action: string) {
  return ACTION_LABEL[action] ?? action;
}

export function formatRemain(sec: number) {
  const s = Math.max(0, Math.floor(sec));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const r = s % 60;
  const p = (n: number) => String(n).padStart(2, "0");
  return h > 0 ? `${p(h)}:${p(m)}:${p(r)}` : `${p(m)}:${p(r)}`;
}

export function formatClock(ms: number) {
  const d = new Date(ms);
  const p = (n: number) => String(n).padStart(2, "0");
  return `${p(d.getHours())}:${p(d.getMinutes())}`;
}

export function remainTone(sec: number) {
  if (sec <= 60) return "danger";
  if (sec <= 300) return "warn";
  return "primary";
}

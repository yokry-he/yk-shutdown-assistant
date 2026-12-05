CREATE TABLE IF NOT EXISTS meta (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS shutdown_rules (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  kind TEXT NOT NULL,
  name TEXT,
  day_type TEXT,
  time_of_day TEXT,
  target_at INTEGER,
  duration_sec INTEGER,
  action TEXT NOT NULL,
  enabled INTEGER NOT NULL DEFAULT 1,
  warn_offsets_sec TEXT,
  skip_date TEXT,
  status TEXT NOT NULL DEFAULT 'pending',
  snooze_used INTEGER NOT NULL DEFAULT 0,
  snoozed_to INTEGER,
  last_fired_on TEXT,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS todos (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  title TEXT NOT NULL,
  note TEXT,
  due_at INTEGER,
  remind_before_min INTEGER,
  repeat_kind TEXT NOT NULL DEFAULT 'none',
  repeat_weekdays INTEGER,
  repeat_until TEXT,
  priority INTEGER NOT NULL DEFAULT 0,
  status TEXT NOT NULL DEFAULT 'open',
  next_fire_at INTEGER,
  snoozed_until INTEGER,
  snooze_used INTEGER NOT NULL DEFAULT 0,
  list_in_warning INTEGER NOT NULL DEFAULT 1,
  completed_at INTEGER,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_todos_next_fire ON todos(next_fire_at);

CREATE TABLE IF NOT EXISTS holidays (
  date TEXT PRIMARY KEY,
  year INTEGER NOT NULL,
  name TEXT NOT NULL,
  is_off_day INTEGER NOT NULL,
  source TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_holidays_year ON holidays(year);

CREATE TABLE IF NOT EXISTS holiday_meta (
  year INTEGER PRIMARY KEY,
  fetched_at INTEGER,
  checked_at INTEGER,
  etag TEXT,
  status TEXT,
  fail_count INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS day_overrides (
  date TEXT PRIMARY KEY,
  day_type TEXT NOT NULL,
  note TEXT,
  created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS settings (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL,
  updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS shutdown_log (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  rule_id INTEGER,
  planned_at INTEGER NOT NULL,
  result TEXT NOT NULL,
  detail TEXT,
  logged_at INTEGER NOT NULL
);

INSERT OR IGNORE INTO meta(key, value) VALUES ('schema_version', '1');

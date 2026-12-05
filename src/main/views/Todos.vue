<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { api } from "../../shared/api";
import { useAppStore } from "../../stores/app";
import { formatClock } from "../../shared/types";

const store = useAppStore();
const filter = ref<"today" | "upcoming" | "done" | "all">("today");
const title = ref("");
const note = ref("");
const due = ref("");
const repeat = ref("none");
const remind = ref(0);
const listInWarning = ref(true);

onMounted(async () => {
  store.todos = await api.todos();
});

const shown = computed(() => {
  const start = new Date();
  start.setHours(0, 0, 0, 0);
  const end = start.getTime() + 86400000;
  return store.todos.filter((todo) => {
    if (filter.value === "done") return todo.status === "done";
    if (filter.value === "all") return true;
    if (todo.status !== "open") return false;
    if (filter.value === "today") return !todo.due_at || todo.due_at < end;
    return !!todo.due_at && todo.due_at >= end;
  });
});

async function save() {
  if (!title.value.trim()) return;
  await api.upsertTodo({
    title: title.value.trim(),
    note: note.value || null,
    due_at: due.value ? new Date(due.value).getTime() : null,
    remind_before_min: remind.value,
    repeat_kind: repeat.value,
    list_in_warning: listInWarning.value,
  });
  title.value = "";
  note.value = "";
  due.value = "";
  store.todos = await api.todos();
}
async function done(id: number) {
  await api.completeTodo(id);
  store.todos = await api.todos();
}
async function later(id: number) {
  await api.snoozeTodo(id);
  store.todos = await api.todos();
}
async function remove(id: number) {
  await api.deleteTodo(id);
  store.todos = await api.todos();
}
const repeatLabel: Record<string, string> = {
  none: "不重复",
  daily: "每天",
  workdays: "工作日",
  restdays: "休息日",
  weekly: "每周",
  monthly: "每月",
};
</script>

<template>
  <section>
    <h1>待办</h1>
    <div class="chips">
      <button v-for="item in [['today','今天'],['upcoming','即将到来'],['done','已完成'],['all','全部']]" :key="item[0]" :class="{ on: filter === item[0] }" @click="filter = item[0] as typeof filter">{{ item[1] }}</button>
    </div>
    <ul>
      <li v-for="todo in shown" :key="todo.id">
        <button class="check" @click="done(todo.id)">{{ todo.status === "done" ? "已完成" : "完成" }}</button>
        <div>
          <strong :class="{ done: todo.status === 'done' }">{{ todo.title }}</strong>
          <small>{{ todo.due_at ? formatClock(todo.due_at) : "无提醒" }} · {{ repeatLabel[todo.repeat_kind] ?? todo.repeat_kind }}</small>
        </div>
        <button @click="later(todo.id)">稍后</button>
        <button @click="remove(todo.id)">删除</button>
      </li>
      <li v-if="!shown.length" class="muted">这里还是空的。</li>
    </ul>
    <h2>新建待办</h2>
    <form @submit.prevent="save">
      <input v-model="title" placeholder="标题" maxlength="120" required />
      <input v-model="note" placeholder="备注" maxlength="2000" />
      <input v-model="due" type="datetime-local" />
      <label>提前 <input v-model.number="remind" type="number" min="0" max="1440" /> 分钟</label>
      <select v-model="repeat">
        <option value="none">不重复</option>
        <option value="daily">每天</option>
        <option value="workdays">工作日</option>
        <option value="weekly">每周</option>
        <option value="restdays">休息日</option>
        <option value="monthly">每月</option>
      </select>
      <label><input v-model="listInWarning" type="checkbox" /> 出现在关机提醒里</label>
      <button class="primary" type="submit">保存</button>
    </form>
  </section>
</template>

<style scoped>
h1 { margin-top: 0; }
.chips, form { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
button, input, select { border: 1px solid var(--border); background: white; border-radius: 8px; padding: 7px 10px; }
button.on, button.primary { background: var(--primary); color: white; border-color: var(--primary); }
ul { list-style: none; padding: 0; background: white; border: 1px solid var(--border); border-radius: 12px; }
li { display: flex; gap: 10px; align-items: center; padding: 10px 12px; border-bottom: 1px solid var(--border); }
li:last-child { border-bottom: 0; }
small { display: block; color: var(--muted); }
.done { color: var(--muted); text-decoration: line-through; }
.muted { color: var(--muted); }
</style>

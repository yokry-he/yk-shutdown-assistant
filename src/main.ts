import { createApp } from "vue";
import { createPinia } from "pinia";
import { createRouter, createWebHashHistory } from "vue-router";
import naive from "naive-ui";
import App from "./App.vue";
import "./styles/tokens.css";

const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: "/", component: () => import("./main/views/Dashboard.vue") },
    { path: "/rules", component: () => import("./main/views/Rules.vue") },
    { path: "/todos", component: () => import("./main/views/Todos.vue") },
    { path: "/calendar", component: () => import("./main/views/Calendar.vue") },
    { path: "/settings", component: () => import("./main/views/Settings.vue") },
  ],
});

createApp(App).use(createPinia()).use(router).use(naive).mount("#app");

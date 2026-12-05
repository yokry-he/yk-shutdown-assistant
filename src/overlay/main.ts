import { createApp } from "vue";
import OverlayApp from "./OverlayApp.vue";
import "../styles/tokens.css";

document.documentElement.classList.add("overlay-root");
createApp(OverlayApp).mount("#app");

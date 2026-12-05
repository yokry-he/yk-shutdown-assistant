import { createApp } from "vue";
import PetApp from "./PetApp.vue";
import "../styles/tokens.css";

document.documentElement.classList.add("pet-root");
createApp(PetApp).mount("#app");

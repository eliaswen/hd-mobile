import { mount } from "svelte";
import "./app.css";
import App from "./App.svelte";
import { i18n } from "./lib/i18n/index.svelte";

// This WebView can run the app.
document.getElementById("outdated-webview")?.remove();

const target = document.getElementById("app");
if (!target) throw new Error("missing #app");

// If a language fails to load, the app starts in English.
void i18n
  .start()
  .catch((error: unknown) => console.error("loading the language", error))
  .then(() => mount(App, { target }));

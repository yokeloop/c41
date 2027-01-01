import "@fontsource-variable/inter";
import "@fontsource/space-mono/700.css";
import "./app.css";
import { mount } from "svelte";
import App from "./App.svelte";
import { settle } from "./telegram";

settle();
mount(App, { target: document.getElementById("app")! });

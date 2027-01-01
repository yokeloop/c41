// c41 as an installed app: installing it, renewing it, and having things ready before they are asked for.
import { active } from "./load.svelte";
import { renewal } from "./route.svelte";
import { saves } from "./saves.svelte";
import { launchData } from "./telegram";

interface Ask extends Event { prompt(): Promise<void>; userChoice: Promise<{ outcome: string }> }
const standing = matchMedia("(display-mode: standalone)");
export const app = $state<{ ask: Ask | null; installed: boolean; later: boolean }>({ ask: null, installed: standing.matches, later: !!safely(() => localStorage.getItem("later")) });
function safely<T>(f: () => T): T | null { try { return f(); } catch { return null; } }
standing.addEventListener("change", () => (app.installed = standing.matches));
addEventListener("beforeinstallprompt", (e) => (e.preventDefault(), (app.ask = e as Ask)));
addEventListener("appinstalled", () => (app.ask = null));
export async function install(): Promise<void> {
  const ask = app.ask;
  if (!ask) return;
  app.ask = null;
  await ask.prompt();
  await ask.userChoice;
}
export const notNow = () => ((app.later = true), safely(() => localStorage.setItem("later", "1")));

/** A newer c41 is taken on the way to another screen, never under the hand. */
export function begin(): void {
  // inside Telegram pages are short visits with keys of their own
  if (launchData || !("serviceWorker" in navigator) || import.meta.env.DEV) return;
  let had = !!navigator.serviceWorker.controller, newer = false;
  navigator.serviceWorker.addEventListener("controllerchange", () => (had ? (newer = true) : (had = true)));
  renewal.due = () => newer && !saves.waiting && !active();
  navigator.serviceWorker.register("/sw.js").then((r) => {
    document.addEventListener("visibilitychange", () => !document.hidden && r.update().catch(() => {}));
  }).catch(() => {});
}

const link = () => (navigator as any).connection as { saveData?: boolean; type?: string } | undefined;
let line: Promise<void> = Promise.resolve();
/** In the installed app: bring these to the device while nothing else is going on. */
export function ready(urls: () => Promise<string[]> | string[], wanted = () => true): void {
  if (!app.installed || launchData || link()?.saveData) return;
  line = line.then(async () => {
    await navigator.serviceWorker?.ready;
    for (const u of await urls()) {
      if (!wanted() || !navigator.onLine) return;
      if (!(await caches.match(u))) await fetch(u, { priority: "low" } as RequestInit).then((r) => r.blob());
    }
  }).catch(() => {});
}
export const films = () => ready(async () => ["/films/index.json", ...((await (await fetch("/films/index.json")).json()) as { file: string }[]).map((f) => `/films/${f.file}`)]);
/** Large copies of a whole roll are some tens of megabytes: not over a mobile connection. */
export const roomy = () => link()?.type !== "cellular";
export const stay = () => void (app.installed && navigator.storage?.persist?.().catch(() => {}));

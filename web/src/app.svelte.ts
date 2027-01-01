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

/**
 * A newer c41 is taken at once while nobody has touched this one since it was opened or came back,
 * and otherwise on the way to another screen: never under the hand.
 */
export function begin(): void {
  if (import.meta.env.DEV) return;
  let newer = false, touched = false;
  renewal.due = () => newer && !saves.waiting && !active();
  const found = () => {
    newer = true;
    if (!touched && !document.hidden && renewal.due()) location.reload();
  };
  for (const e of ["pointerdown", "keydown"]) addEventListener(e, () => (touched = true), { capture: true, passive: true });

  let look: () => Promise<unknown>;
  if (launchData || !("serviceWorker" in navigator)) {
    // no worker inside Telegram: the page asks the server which one is the newest
    const mine = document.querySelector<HTMLScriptElement>("script[src]")?.getAttribute("src");
    look = async () => {
      const now = (await (await fetch("/", { cache: "no-store" })).text()).match(/src="(\/assets\/[^"]+\.js)"/)?.[1];
      // once for each: a browser that gives the old page again is not asked in circles
      if (!now || !mine || now === mine || safely(() => sessionStorage.getItem("took")) === now) return;
      renewal.due = () => newer && !saves.waiting && !active() && (safely(() => sessionStorage.setItem("took", now)), true);
      found();
    };
  } else {
    let had = !!navigator.serviceWorker.controller;
    navigator.serviceWorker.addEventListener("controllerchange", () => (had ? found() : (had = true)));
    const r = navigator.serviceWorker.register("/sw.js");
    look = async () => (await r).update();
  }
  const again = () => void look().catch(() => {});
  if (launchData) again();
  document.addEventListener("visibilitychange", () => { if (!document.hidden) { touched = false; again(); } });
  setInterval(() => !document.hidden && again(), 300_000);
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

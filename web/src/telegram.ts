// c41 inside Telegram. Its own script (telegram-web-app.js) does the same few things; no script of
// anyone else's runs on this page, so they are done here. The launch data comes in the address after #.
// Requests go out, and events come in, in three ways: the apps on a phone, the app on a computer, and
// a frame inside web.telegram.org.
const kept = { get: () => { try { return sessionStorage.getItem("launch"); } catch { return null; } }, set: (v: string) => { try { sessionStorage.setItem("launch", v); } catch {} } };
const launch = new URLSearchParams(location.hash.slice(1) || kept.get() || "");
// a reload of the page inside Telegram has the address without it
if (launch.has("tgWebAppData")) kept.set(launch.toString());
/** Signed by Telegram, checked by the server; empty outside Telegram. */
export const launchData = launch.get("tgWebAppData") ?? "";

const w = window as any;
const framed = window.parent !== window && !!launchData;
type Way = (name: string, data: object) => void;
function way(): Way | null {
  if (w.TelegramWebviewProxy) return (name, data) => w.TelegramWebviewProxy.postEvent(name, JSON.stringify(data));
  if (w.external && "notify" in w.external) return (name, data) => w.external.notify(JSON.stringify({ eventType: name, eventData: data }));
  if (framed) return (name, data) => window.parent.postMessage(JSON.stringify({ eventType: name, eventData: data }), "https://web.telegram.org");
  return null;
}
const out = way();
/** Telegram is around and hears us: its own Back and downloads are there, ours are put away. */
export const inTelegram = !!out && !!launchData;
const tell: Way = (name, data = {}) => { if (inTelegram) out!(name, data); };

const hears = new Map<string, () => void>();
if (inTelegram) {
  const receiveEvent = (name: string) => hears.get(name)?.();
  w.Telegram = { ...w.Telegram, WebView: { ...w.Telegram?.WebView, receiveEvent } };
  w.TelegramGameProxy = { ...w.TelegramGameProxy, receiveEvent };
  w.TelegramGameProxy_receiveEvent = receiveEvent;
  if (framed) addEventListener("message", (e) => {
    if (e.source !== window.parent || e.origin !== "https://web.telegram.org") return;
    try { receiveEvent(JSON.parse(e.data).eventType); } catch {}
  });
}

/** Black all over and the whole height; the signed data leaves the address. */
export function settle(): void {
  if (launchData) history.replaceState(null, "", location.pathname + location.search);
  if (!inTelegram) return;
  document.documentElement.classList.add("tg");
  if (framed) tell("iframe_ready", {});
  tell("web_app_ready", {});
  tell("web_app_expand", {});
  tell("web_app_setup_swipe_behavior", { allow_vertical_swipe: false });
  for (const part of ["header", "background", "bottom_bar"]) tell(`web_app_set_${part}_color`, { color: "#000000" });
}
/** Telegram's own Back: there while there is somewhere to go back to. */
export const backButton = (on: boolean) => tell("web_app_setup_back_button", { is_visible: on });
export const onBack = (f: () => void) => void hears.set("back_button_pressed", f);
/** The same page in the phone's browser, where it can be installed. */
export const outside = () => tell("web_app_open_link", { url: `${location.origin}/` });
/** Telegram's own download of a file (Bot API 8.0); an older app opens the address in the browser. */
export function download(url: string, name: string): void {
  if (parseFloat(launch.get("tgWebAppVersion") ?? "0") >= 8) tell("web_app_request_file_download", { url, file_name: name });
  else tell("web_app_open_link", { url });
}

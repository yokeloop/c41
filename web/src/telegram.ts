// c41 inside Telegram, as in grain: the launch data comes in the address after #, a few requests go
// through TelegramWebviewProxy, and no script of anyone else's runs on the page.
// where cookies are off the store of the tab may be off too
const kept = { get: () => { try { return sessionStorage.getItem("launch"); } catch { return null; } }, set: (v: string) => { try { sessionStorage.setItem("launch", v); } catch {} } };
const launch = new URLSearchParams(location.hash.slice(1) || kept.get() || "");
// a reload of the page inside Telegram has the address without it
if (launch.has("tgWebAppData")) kept.set(launch.toString());
/** Signed by Telegram, checked by the server; empty outside Telegram. */
export const launchData = launch.get("tgWebAppData") ?? "";
const proxy = (window as any).TelegramWebviewProxy as { postEvent(name: string, data: string): void } | undefined;
export const inTelegram = !!proxy || !!launchData;
const tell = (name: string, data: object = {}) => proxy?.postEvent(name, JSON.stringify(data));

/** Black all over and the whole height; the signed data leaves the address. */
export function settle(): void {
  if (!inTelegram) return;
  document.documentElement.classList.add("tg");
  history.replaceState(null, "", location.pathname + location.search);
  tell("web_app_ready");
  tell("web_app_expand");
  tell("web_app_setup_swipe_behavior", { allow_vertical_swipe: false });
  for (const part of ["header", "background", "bottom_bar"]) tell(`web_app_set_${part}_color`, { color: "#000000" });
}
/** Telegram's own Back: there while there is somewhere to go back to. */
export const backButton = (on: boolean) => tell("web_app_setup_back_button", { is_visible: on });
export function onBack(f: () => void): void {
  if (!inTelegram) return;
  const w = window as any;
  w.Telegram = { ...w.Telegram, WebView: { ...w.Telegram?.WebView, receiveEvent: (name: string) => name === "back_button_pressed" && f() } };
}
/** Telegram's own download of a file (Bot API 8.0); an older app opens the address in the browser. */
export function download(url: string, name: string): void {
  if (parseFloat(launch.get("tgWebAppVersion") ?? "0") >= 8) tell("web_app_request_file_download", { url, file_name: name });
  else tell("web_app_open_link", { url });
}

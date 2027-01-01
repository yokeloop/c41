// c41 inside Telegram, as in grain: the launch data comes in the address after #, a few requests go
// through TelegramWebviewProxy, and no script of anyone else's runs on the page.
const launch = new URLSearchParams(location.hash.slice(1));
/** Signed by Telegram, checked by the server; empty outside Telegram. */
export const launchData = launch.get("tgWebAppData") ?? "";
const proxy = (window as any).TelegramWebviewProxy as { postEvent(name: string, data: string): void } | undefined;
export const inTelegram = !!proxy || !!launchData;
const tell = (name: string, data: object = {}) => proxy?.postEvent(name, JSON.stringify(data));

/** Black all over and the whole height; the signed data leaves the address. */
export function settle(): void {
  if (!inTelegram) return;
  history.replaceState(null, "", location.pathname + location.search);
  tell("web_app_ready");
  tell("web_app_expand");
  for (const part of ["header", "background", "bottom_bar"]) tell(`web_app_set_${part}_color`, { color: "#000000" });
}

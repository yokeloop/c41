import { backButton, onBack } from "./telegram";
// "/", "/new", "/account", "/about", "/r/<roll>", "/r/<roll>/<photo>", "/r/<roll>/v/<version>"
export const route = $state({ path: location.pathname });
let depth = 0;
/** Whether a newer c41 waits to be taken. */
export const renewal = { due: () => false };
const show = () => ((route.path = location.pathname), backButton(route.path !== "/"));
export function go(path: string, replace = false): void {
  if (!replace && renewal.due()) return location.assign(path);
  if (!replace) depth++;
  history[replace ? "replaceState" : "pushState"](null, "", path);
  show();
}
/** A step without an address of its own: something opened over the screen, Back closes it. */
export function push(): void {
  depth++;
  history.pushState(null, "", location.href);
}
/** One step back; `up` is where that is when the page was opened right here. */
export function back(up: string): void {
  if (depth > 0) history.back();
  else if (up) go(up, true);
}
export const link = (path: string) => (e: MouseEvent) => {
  if (e.metaKey || e.ctrlKey || e.shiftKey) return;
  e.preventDefault();
  go(path);
};
addEventListener("popstate", () => ((depth = Math.max(0, depth - 1)), show()));
const upOf = (p: string) => { const s = p.split("/"); return s[1] === "r" && s.length > 3 && s[3] !== "v" ? `/r/${s[2]}` : p === "/about" || p === "/privacy" ? "/account" : "/"; };
onBack(() => back(upOf(route.path)));
show();

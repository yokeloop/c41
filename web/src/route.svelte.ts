import { backButton, onBack } from "./telegram";
// "/", "/new", "/r/<roll>", "/r/<roll>/<photo>"
export const route = $state({ path: location.pathname });
let depth = 0;
const show = () => ((route.path = location.pathname), backButton(route.path !== "/"));
export function go(path: string, replace = false): void {
  if (!replace) depth++;
  history[replace ? "replaceState" : "pushState"](null, "", path);
  show();
}
/** One step back; `up` is where that is when the page was opened right here. */
export function back(up: string): void {
  if (depth > 0) history.back();
  else go(up, true);
}
addEventListener("popstate", () => ((depth = Math.max(0, depth - 1)), show()));
onBack(() => back(route.path.split("/").length > 3 ? route.path.split("/").slice(0, 3).join("/") : "/"));
show();

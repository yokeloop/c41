import { svelte } from "@sveltejs/vite-plugin-svelte";
import { createHash } from "node:crypto";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { defineConfig, type Plugin } from "vite";

/** Everything in a folder, as one short mark. */
function markOf(...paths: string[]): string {
  const h = createHash("sha256");
  for (const p of paths) for (const f of p.endsWith("/") ? readdirSync(p, { recursive: true, withFileTypes: true }).filter((f) => f.isFile()).map((f) => join(f.parentPath, f.name)).sort() : [p]) h.update(f).update(readFileSync(f));
  return h.digest("hex").slice(0, 12);
}
/** sw.js with the list of what the app is made of. */
const worker: Plugin = {
  name: "worker",
  apply: "build",
  enforce: "post",
  generateBundle(_, bundle) {
    // of the fonts only the Latin letters; the others come when a name needs them
    const built = Object.keys(bundle).filter((f) => f.startsWith("assets/") && (!/\.woff2?$/.test(f) || /-latin-(wght|700)[^/]*\.woff2$/.test(f))).map((f) => `/${f}`).sort();
    const files = ["/", "/mark.svg", "/app.webmanifest", "/icons/192.png", ...built];
    const source = readFileSync("sw.js", "utf8");
    const page = bundle["index.html"];
    const version = createHash("sha256").update(source).update(markOf("public/mark.svg", "public/app.webmanifest", "public/icons/")).update(page?.type === "asset" ? page.source : "").update(files.join()).digest("hex").slice(0, 12);
    this.emitFile({ type: "asset", fileName: "sw.js", source: source.replace("%VERSION%", version).replace("%FILMS%", markOf("public/films/")).replace('["%FILES%"]', JSON.stringify(files)) });
  },
};
// fonts stay files: the page's own policy takes them from this address only
export default defineConfig({ plugins: [svelte(), worker], build: { assetsInlineLimit: 0 }, server: { proxy: { "/api": process.env.C41 ?? "http://127.0.0.1:8080" } } });

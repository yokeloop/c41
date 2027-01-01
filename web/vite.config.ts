import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vite";
// fonts stay files: the page's own policy takes them from this address only
export default defineConfig({ plugins: [svelte()], build: { assetsInlineLimit: 0 }, server: { proxy: { "/api": process.env.C41 ?? "http://127.0.0.1:8080" } } });

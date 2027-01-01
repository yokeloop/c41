<script lang="ts">
  // Photos that came from the phone's Share: into a new roll or one that is there.
  import { call, count, type RollLine } from "./api";
  import Icon from "./Icon.svelte";
  import { load } from "./load.svelte";
  import { go } from "./route.svelte";
  import { written } from "./store";
  let files = $state.raw<File[] | null>(null);
  let rolls = $state<RollLine[]>([]);
  let name = $state(new Date().toLocaleDateString("en-GB", { weekday: "long", day: "numeric", month: "long" }).replace(",", ""));
  let busy = $state(false), error = $state("");
  async function look() {
    try {
      const c = await caches.open("shared");
      files = await Promise.all((await c.keys()).map(async (k) => {
        const r = (await c.match(k))!, type = r.headers.get("content-type") ?? "image/jpeg";
        return new File([await r.blob()], decodeURIComponent(r.headers.get("x-name") ?? "photo.jpg"), { type, lastModified: Number(r.headers.get("x-at")) });
      }));
    } catch { files = []; }
  }
  look();
  call<RollLine[]>("GET", "/api/rolls").then((r) => (rolls = r), () => {});
  const away = () => caches.delete("shared").catch(() => {});
  async function into(id?: string) {
    if (busy || !files?.length) return;
    busy = true;
    error = "";
    try {
      id ??= (await call<{ id: string }>("POST", "/api/rolls", { name })).id;
      load(id, files);
      // here until they lie with the files on their way
      written().then((ok) => ok && away());
      go(`/r/${id}`, true);
    } catch (e) { error = (e as Error).message; }
    busy = false;
  }
</script>

<header><button class="ic" aria-label="Close" onclick={() => (away(), go("/", true))}><Icon name="cross" /></button><b class="title">{files?.length ? `Load ${count(files.length, "photo")}` : "Load photos"}</b></header>
<main>
  {#if files?.length}
    <label class="name">Name of the roll<input type="text" maxlength="120" bind:value={name} autocomplete="off" /></label>
    <div class="note"><button class="btn main" disabled={busy} onclick={() => into()}><Icon name="plus" size={22} />New roll</button></div>
    {#if error}<p class="note" role="alert">{error}</p>{/if}
    {#if rolls.length}<h1>Or add to a roll</h1>{/if}
    {#each rolls as r (r.id)}<button class="item" disabled={busy} onclick={() => into(r.id)}><span class="of">{r.name}</span><small>{count(r.photos, "photo")}</small></button>{/each}
  {:else if files}
    <p class="note">No photos came through. Choose them in the gallery and press Share again, or load them here.</p>
    <div class="note"><button class="btn" onclick={() => go("/new", true)}>New roll</button></div>
  {/if}
</main>

<style>
  .name { display: block; padding: 12px 16px 16px; font-size: 14px; color: var(--dim); } .btn { width: 100%; }
  .name input { display: block; width: 100%; height: 52px; margin-top: 6px; background: none; color: var(--fg); border: 1px solid var(--line); border-radius: 12px; padding: 0 14px; font: 500 17px var(--font); }
  h1 { font-size: 22px; padding: 16px 16px 12px; } .of { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>

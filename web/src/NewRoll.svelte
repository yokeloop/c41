<script lang="ts">
  import { call } from "./api";
  import Icon from "./Icon.svelte";
  import { load } from "./load.svelte";
  import { back, go } from "./route.svelte";
  import { inTelegram } from "./telegram";
  let name = $state(new Date().toLocaleDateString("en-GB", { weekday: "long", day: "numeric", month: "long" }).replace(",", ""));
  let busy = $state(false), error = $state("");
  async function chosen(e: Event) {
    const input = e.currentTarget as HTMLInputElement, files = [...(input.files ?? [])];
    input.value = "";
    if (!files.length || busy) return;
    busy = true;
    error = "";
    try {
      const { id } = await call<{ id: string }>("POST", "/api/rolls", { name });
      load(id, files);
      go(`/r/${id}`, true);
    } catch (x) {
      error = (x as Error).message;
    }
    busy = false;
  }
</script>

<header>{#if !inTelegram}<button class="ic" aria-label="Close" onclick={() => back("/")}><Icon name="cross" /></button>{/if}<b class="title">New roll</b></header>
<main>
  <label class="name">Name of the roll<input type="text" maxlength="120" bind:value={name} autocomplete="off" /></label>
  <h1>Load photos</h1>
  <!-- "image/*" opens the gallery of a phone, "image/jpeg,.jpg" the files and a card that is plugged in -->
  <label class="way"><span class="sign"><Icon name="phone" size={28} /></span><span class="what"><b>From this phone</b><small>Choose in the gallery, many at once</small></span><Icon name="next" size={20} /><input type="file" multiple accept="image/*" onchange={chosen} disabled={busy} /></label>
  <label class="way"><span class="sign"><Icon name="card" size={28} /></span><span class="what"><b>From a camera or a card</b><small>Plug it in and choose the files</small></span><Icon name="next" size={20} /><input type="file" multiple accept=".jpg,.jpeg,.dng,application/octet-stream" onchange={chosen} disabled={busy} /></label>
  <p class="note top">{#if error}<span role="alert">{error}</span>{:else}JPEG, or DNG from a phone that shoots RAW, up to 50 MB each. Both of one shot become one photo. The originals are never changed.{/if}</p>
</main>

<style>
  .name { display: block; padding: 12px 16px 24px; font-size: 14px; color: var(--dim); }
  .name input { display: block; width: 100%; height: 52px; margin-top: 6px; background: none; color: var(--fg); border: 1px solid var(--line); border-radius: 12px; padding: 0 14px; font: 500 17px var(--font); }
  h1 { font-size: 22px; padding: 0 16px 12px; }
  .way { position: relative; display: flex; align-items: center; gap: 16px; padding: 16px; border-top: 1px solid var(--hair); min-height: 72px; cursor: pointer; }
  .way:focus-within { outline: 2px solid var(--acc); outline-offset: -2px; }
  .way input { position: absolute; inset: 0; opacity: 0; cursor: pointer; width: 100%; font-size: 0; }
  .sign { color: var(--acc); display: flex; } .what { flex: 1; } .what b { display: block; font-size: 17px; font-weight: 600; } small { font-size: 14px; color: var(--dim); }
  .top { border-top: 1px solid var(--hair); padding-top: 16px; }
</style>

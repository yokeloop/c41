<script lang="ts">
  // A roll as it stands now: loading, choosing, editing, and the way to its next version.
  import { ask, call, count, frameOf, src, type Photo, type Roll } from "./api";
  import { ready, roomy } from "./app.svelte";
  import Editor from "./ed/Editor.svelte";
  import { isPlain } from "./ed/edit";
  import type { Frame, Step } from "./ed/types";
  import Icon from "./Icon.svelte";
  import { active, clear, load, loading, onLanded } from "./load.svelte";
  import Num from "./Num.svelte";
  import { back, go, link } from "./route.svelte";
  import { keep as keepOf, over as overlay, save, saves, settled } from "./saves.svelte";
  import { forgetPictures } from "./store";
  import { inTelegram } from "./telegram";
  let { id, photo }: { id: string; photo: string } = $props();
  let roll = $state<Roll | null>(null);
  let error = $state(""), old = $state(false);
  let asking = $state<"" | "develop" | "delete" | "more">("");
  let busy = $state(false);
  async function look() {
    const asked = performance.now();
    try {
      const { data: r, kept } = await ask<Omit<Roll, "photos"> & { photos: Photo[] }>("GET", `/api/rolls/${id}`);
      const now: Roll = $state({ ...r, photos: r.photos.map(frameOf) });
      overlay(now.photos, kept, asked);
      roll = now;
      old = kept;
      // the list a device remembers knows this roll as well
      if (!kept && navigator.serviceWorker?.controller) call("GET", "/api/rolls").catch(() => {});
      error = "";
    } catch (e) { error = (e as Error).message; }
  }
  let here = true;
  const online = () => old && look();
  $effect(() => {
    look().then(() => ready(() => (roomy() ? (roll?.photos ?? []).map((p) => src(p.id, "m")) : []), () => here));
    addEventListener("online", online);
    return () => ((here = false), removeEventListener("online", online));
  });

  const all = $derived(loading.items[id] ?? []);
  const items = $derived(all.filter((i) => i.state !== "skip"));
  const skipped = $derived(all.filter((i) => i.state === "skip"));
  const raw = $derived(skipped.every((i) => /\.(dng|raw|raf|arw|cr[23]|nef|orf|rw2)$/i.test(i.name)));
  const over = $derived(all.length > 0 && !active(id));
  const done = $derived(items.filter((i) => i.state === "done").length);
  const bad = $derived(items.filter((i) => i.state === "bad"));
  const share = $derived(items.reduce((s, i) => s + i.sent, 0) / Math.max(1, items.reduce((s, i) => s + i.size, 0)));
  onLanded((r, p) => { if (r === id && roll && !roll.photos.some((x) => x.id === p.id)) roll.photos.push(frameOf(p)); });
  // all landed: the server's order, by the time they were taken
  $effect(() => { if (over) settled().then(look).then(() => !bad.length && !skipped.length && clear(id)); });

  const photos = $derived(roll?.photos ?? []);
  const kept = $derived(photos.filter((p) => p.keep).length);
  const open = $derived(photos.find((p) => p.id === photo));
  // what differs from the last version: the server's word, and what was touched since
  let touched = $state<Record<string, true>>({});
  const changed = $derived(new Set([...(roll?.changed ?? []), ...Object.keys(touched)]));
  function decide(p: Frame, keep: boolean) {
    if (p.keep === keep) return;
    p.keep = keep;
    touched[p.id] = true;
    keepOf(p);
  }
  const history = (p: string) => settled().then(() => call<Step[]>("GET", `/api/photos/${p}/steps`));
  function leave() {
    back(`/r/${id}`);
    settled().then(look).then(() => (touched = {}));
  }
  async function develop() {
    busy = true;
    try {
      await settled();
      const { n } = await call<{ n: number }>("POST", `/api/rolls/${id}/develop`);
      go(`/r/${id}/v/${n}`);
    } catch (e) { error = (e as Error).message; asking = ""; }
    busy = false;
  }
  async function remove() {
    try { await call("DELETE", `/api/rolls/${id}`); clear(id); await forgetPictures(); go("/", true); } catch (e) { error = (e as Error).message; asking = ""; }
  }
  async function rename(e: Event) {
    const name = (e.currentTarget as HTMLInputElement).value.trim();
    if (!roll || !name || name === roll.name) return;
    const was = roll.name;
    roll.name = name;
    try { await call("PATCH", `/api/rolls/${id}`, { name }); } catch (x) { roll.name = was; error = (x as Error).message; }
  }
  function more(e: Event) {
    const i = e.currentTarget as HTMLInputElement;
    load(id, [...(i.files ?? [])]);
    i.value = "";
  }
</script>

<header>
  {#if !inTelegram}<button class="ic" aria-label="Back to the rolls" onclick={() => back("/")}><Icon name="back" /></button>{/if}
  <span class="title"><b>{roll?.name ?? ""}</b>{#if roll}<small>{count(photos.length, "photo")}{#if kept < photos.length}, {kept} kept{/if}</small>{/if}</span>
  <label class="ic" title="Load more photos"><Icon name="plus" /><input type="file" multiple accept="image/*" aria-label="Load more photos" onchange={more} /></label>
  <button class="ic" aria-label="Name and delete" aria-expanded={asking === "more"} onclick={() => (asking = asking === "more" ? "" : "more")}><Icon name="more" /></button>
</header>
<main>
  {#if asking === "more" && roll}<label class="name">Name of the roll<input type="text" maxlength="120" value={roll.name} onchange={rename} autocomplete="off" /></label><button class="item" onclick={() => (asking = "delete")}><Icon name="bin" size={22} /><span>Delete the roll</span><small></small></button>{/if}
  {#if old && !error && !saves.error}<p class="note" role="status">No connection. You can edit what this device remembers; edits go out when it is back.</p>{/if}
  {#if error || saves.error}<p class="note" role="alert">{error || saves.error} {#if error}<button class="link" onclick={look}>Try again</button>{/if}</p>{/if}
  {#if roll && (roll.versions.length || roll.going)}
    <nav class="tabs" aria-label="Versions">
      <a class="on" aria-current="page" href="/r/{id}">Now{#if changed.size}, {changed.size} changed{/if}</a>
      {#if roll.going}<a href="/r/{id}/v/{roll.going}" onclick={link(`/r/${id}/v/${roll.going}`)}>Developing</a>{/if}
      {#each roll.versions as v (v.n)}<a href="/r/{id}/v/{v.n}" onclick={link(`/r/${id}/v/${v.n}`)}>Version {v.n}</a>{/each}
    </nav>
  {/if}
  {#if items.length && !over}
    <div class="load" role="status"><h1>Loading {Math.min(done + 1, items.length)} of {items.length}</h1><div class="bar"><div style:transform="scaleX({share})"></div></div><p>{loading.offline ? "No connection. Loading goes on by itself when it is back." : "Keep c41 open. You can already edit what has loaded. If it closes, loading goes on when you open it again."}</p></div>
  {/if}
  {#if skipped.length}<p class="note" role="status"><b>{count(skipped.length, raw ? "RAW file" : "file")} left on your device</b><br />c41 takes JPEG only.{#if raw}{' '}A phone that shoots RAW usually keeps a JPEG of the same photo next to it: choose that one.{/if}{#if over && !bad.length} <br /><button class="link" onclick={() => clear(id)}>Close</button>{/if}</p>{/if}
  {#if bad.length}<div class="note" role="alert"><b>{count(bad.length, "file")} did not load</b>{#each bad as b (b.key)}<br />{b.name}: {b.error}{/each}{#if over} <br /><button class="link" onclick={() => clear(id)}>Close</button>{/if}</div>{/if}
  {#if roll && !photos.length && !all.length}<p class="note">This roll is empty. Load photos with the plus above.</p>{/if}
  <div class="grid">
    {#each photos as p, k (p.id)}
      <a href="/r/{id}/{p.id}" onclick={link(`/r/${id}/${p.id}`)} aria-label="Frame {k + 1}{p.keep ? '' : ', left out'}"><span class={["cell", !p.keep && "out"]} data-id={p.id}><img src={src(p.id, "s", p.rev)} alt="" loading="lazy" /></span><span class="edge"><Num n={k + 1} />{#if !p.keep}left out{:else if roll?.version && changed.has(p.id)}<span class="warm">new</span>{:else if !isPlain(p.edit)}edited{/if}</span></a>
    {/each}
  </div>
</main>
{#if asking === "delete"}
  <footer><p role="alert">Delete this roll with {photos.length === 1 ? "its photo" : `all ${photos.length} photos`}? The originals in c41 and the finished photos go too.</p><button class="btn" onclick={() => (asking = "")}>Keep it</button><button class="btn danger" onclick={remove}>Delete</button></footer>
{:else if asking === "develop" && roll}
  <footer><div class="ask"><h1>Develop {count(kept, "photo")}?</h1><p>{roll.version ? `Only what has changed is made again. Version ${roll.version} stays as it is.` : "Your edits go into finished JPEGs, full size, and become version 1. You can go on editing after that and develop again."} The place where a photo was taken is not written into it.</p></div><button class="btn" onclick={() => (asking = "")}>Not yet</button><button class="btn main" disabled={busy} onclick={develop}>Develop</button></footer>
{:else if roll && kept && !roll.going && (!roll.version || changed.size)}
  <footer><button class="btn main" disabled={items.length > 0 && !over} onclick={() => (asking = "develop")}>{roll.version ? `Develop version ${Math.max(...roll.versions.map((v) => v.n)) + 1}` : `Develop ${kept}`}</button></footer>
{/if}

{#if open}<Editor frame={open} list={photos} move={(f) => go(`/r/${id}/${f.id}`, true)} close={leave} {decide} save={(f, e, l) => ((touched[f.id] = true), save(f, e, l))} {history} />{/if}

<style>
  .title b { display: block; font-size: 16px; line-height: 20px; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; } .title small { font-size: 13px; line-height: 17px; font-weight: 400; color: var(--dim); }
  label.ic { position: relative; cursor: pointer; } label.ic input { position: absolute; inset: 0; width: 100%; opacity: 0; cursor: pointer; font-size: 0; } label.ic:focus-within { outline: 2px solid var(--acc); }
  .name { display: block; padding: 8px 16px 16px; font-size: 14px; color: var(--dim); } .name input { display: block; width: 100%; height: 52px; margin-top: 6px; background: none; color: var(--fg); border: 1px solid var(--line); border-radius: 12px; padding: 0 14px; font: 500 17px var(--font); }
  .load { padding: 4px 16px 14px; } .load h1 { font-size: 22px; } .load p { font-size: 14px; color: var(--dim); } .bar { height: 4px; border-radius: 2px; background: var(--hair); margin: 10px 0 8px; overflow: hidden; } .bar div { height: 4px; background: var(--acc); transform-origin: left; transition: transform .2s; }
  .out { opacity: .35; } .warm { color: var(--acc); }
  footer p { flex: 1 1 100%; color: var(--dim); font-size: 15px; } .ask { flex: 1 1 100%; } .ask h1 { font-size: 22px; padding-bottom: 6px; } .danger { color: var(--rej); } .btn:disabled { opacity: .5; }
</style>

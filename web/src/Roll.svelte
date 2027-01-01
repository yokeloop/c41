<script lang="ts">
  import { call, count, src, type Photo, type Roll } from "./api";
  import Icon from "./Icon.svelte";
  import { active, clear, load, loading, onLanded } from "./load.svelte";
  import Num from "./Num.svelte";
  import { back, go } from "./route.svelte";
  import { inTelegram } from "./telegram";
  let { id, photo }: { id: string; photo: string } = $props();
  let roll = $state<Roll | null>(null);
  let error = $state("");
  let asking = $state(false);
  const look = () => call<Roll>("GET", `/api/rolls/${id}`).then((r) => ((roll = r), (error = "")), (e) => (error = e.message));
  $effect(() => void look());

  const items = $derived(loading.items[id] ?? []);
  const over = $derived(items.length > 0 && !active(id));
  const done = $derived(items.filter((i) => i.state === "done").length);
  const bad = $derived(items.filter((i) => i.state === "bad"));
  const share = $derived(items.reduce((s, i) => s + i.sent, 0) / Math.max(1, items.reduce((s, i) => s + i.size, 0)));
  onLanded((r, p) => { if (r === id && roll && !roll.photos.some((x) => x.id === p.id)) roll.photos.push(p); });
  // all landed: the server's order, by the time they were taken
  $effect(() => { if (over) look().then(() => !bad.length && clear(id)); });

  const photos = $derived(roll?.photos ?? []);
  const kept = $derived(photos.filter((p) => p.keep).length);
  const at = $derived(photos.findIndex((p) => p.id === photo));
  const now = $derived(photos[at]);
  const turn = (d: number) => { const p = photos[at + d]; if (p) go(`/r/${id}/${p.id}`, true); };
  async function decide(p: Photo, keep: boolean) {
    const was = p.keep;
    p.keep = keep;
    try { await call("PATCH", `/api/photos/${p.id}`, { keep }); } catch (e) { p.keep = was; error = (e as Error).message; }
  }
  async function remove() {
    try { await call("DELETE", `/api/rolls/${id}`); clear(id); go("/", true); } catch (e) { error = (e as Error).message; asking = false; }
  }
  function more(e: Event) {
    const i = e.currentTarget as HTMLInputElement;
    load(id, [...(i.files ?? [])]);
    i.value = "";
  }
  function keys(e: KeyboardEvent) {
    if (!now) return;
    if (e.key === "ArrowLeft") turn(-1);
    else if (e.key === "ArrowRight") turn(1);
    else if (e.key === "Escape") back(`/r/${id}`);
    else if (e.key === "x") decide(now, false);
    else if (e.key === "p") decide(now, true);
  }
  let x0 = 0, y0 = 0;
  const down = (e: TouchEvent) => ((x0 = e.touches.length === 1 ? e.touches[0].clientX : NaN), (y0 = e.touches[0].clientY));
  const up = (e: TouchEvent) => { const dx = e.changedTouches[0].clientX - x0; if (Math.abs(dx) > 50 && Math.abs(dx) > 2 * Math.abs(e.changedTouches[0].clientY - y0)) turn(dx < 0 ? 1 : -1); };
</script>

<svelte:window onkeydown={keys} />

{#if now}
  <div class="view">
    <header>{#if !inTelegram}<button class="ic" aria-label="Back to the roll" onclick={() => back(`/r/${id}`)}><Icon name="back" /></button>{/if}<span class="title of"><Num n={at + 1} /> of {photos.length}</span></header>
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="pic" ontouchstart={down} ontouchend={up}>{#key now.id}<img src={src(now.id, "m")} alt="Frame {at + 1}, {now.name}" class={{ out: !now.keep }} style:background-image="url({src(now.id, 's')})" style:aspect-ratio="{now.width}/{now.height}" />{/key}</div>
    <div class="under">
      <button class="ic" aria-label="The frame before" disabled={at === 0} onclick={() => turn(-1)}><Icon name="back" /></button>
      <span class="say" role="group" aria-label="Decision">
        <button aria-pressed={!now.keep} class={{ no: !now.keep }} aria-label="Leave this photo out" onclick={() => decide(now, false)}><Icon name="cross" size={27} bold={!now.keep} /></button>
        <button aria-pressed={now.keep} class={{ yes: now.keep }} aria-label="Keep this photo" onclick={() => decide(now, true)}><Icon name="tick" size={27} bold={now.keep} /></button>
      </span>
      <button class="ic" aria-label="The next frame" disabled={at === photos.length - 1} onclick={() => turn(1)}><Icon name="next" /></button>
    </div>
  </div>
{:else}
  <header>
    {#if !inTelegram}<button class="ic" aria-label="Back to the rolls" onclick={() => back("/")}><Icon name="back" /></button>{/if}
    <span class="title"><b>{roll?.name ?? ""}</b>{#if roll}<small>{count(photos.length, "photo")}{#if kept < photos.length}, {kept} kept{/if}</small>{/if}</span>
    <label class="ic" title="Load more photos"><Icon name="plus" /><input type="file" multiple accept="image/*" aria-label="Load more photos" onchange={more} /></label>
    <button class="ic" aria-label="Delete the roll" onclick={() => (asking = true)}><Icon name="bin" size={22} /></button>
  </header>
  <main>
    {#if error}<p class="note" role="alert">{error} <button class="link" onclick={look}>Try again</button></p>{/if}
    {#if items.length && !over}
      <div class="load" role="status"><h1>Loading {Math.min(done + 1, items.length)} of {items.length}</h1><div class="bar"><div style:transform="scaleX({share})"></div></div><p>{loading.offline ? "No connection. Loading goes on by itself when it is back." : "Keep c41 open. If the connection drops, loading goes on from the same place."}</p></div>
    {/if}
    {#if bad.length}<div class="note" role="alert"><b>{count(bad.length, "file")} did not load</b>{#each bad as b (b.key)}<br />{b.name}: {b.error}{/each}{#if over} <br /><button class="link" onclick={() => clear(id)}>Close</button>{/if}</div>{/if}
    {#if roll && !photos.length && !items.length}<p class="note">This roll is empty. Load photos with the plus above.</p>{/if}
    <div class="grid">
      {#each photos as p, k (p.id)}
        <a href="/r/{id}/{p.id}" onclick={(e) => (e.preventDefault(), go(`/r/${id}/${p.id}`))} aria-label="Frame {k + 1}{p.keep ? '' : ', left out'}"><span class={["cell", !p.keep && "out"]}><img src={src(p.id, "s")} alt="" loading="lazy" /></span><span class="edge"><Num n={k + 1} />{#if !p.keep}<small>left out</small>{/if}</span></a>
      {/each}
    </div>
  </main>
  {#if asking}
    <footer class="ask"><p role="alert">Delete this roll with {photos.length === 1 ? "its photo" : `all ${photos.length} photos`}? The originals in c41 go too.</p><button class="btn" onclick={() => (asking = false)}>Keep it</button><button class="btn danger" onclick={remove}>Delete</button></footer>
  {/if}
{/if}

<style>
  small { font-weight: 400; } .title b { display: block; font-size: 16px; line-height: 20px; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; } small { font-size: 13px; line-height: 17px; color: var(--dim); } .of { color: var(--dim); font-size: 13px; }
  label.ic { position: relative; cursor: pointer; } label.ic input { position: absolute; inset: 0; width: 100%; opacity: 0; cursor: pointer; font-size: 0; } label.ic:focus-within { outline: 2px solid var(--acc); }
  .load { padding: 4px 16px 14px; } .load h1 { font-size: 22px; } .load p { font-size: 14px; color: var(--dim); } .bar { height: 4px; border-radius: 2px; background: var(--hair); margin: 10px 0 8px; overflow: hidden; } .bar div { height: 4px; background: var(--acc); transform-origin: left; transition: transform .2s; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(31%, 150px), 1fr)); gap: 6px 4px; padding: 4px; }
  .cell { display: block; aspect-ratio: 4 / 5; background: var(--hair); overflow: hidden; } .cell img { display: block; width: 100%; height: 100%; object-fit: cover; } .out { opacity: .35; }
  .edge { display: flex; justify-content: space-between; align-items: center; height: 20px; padding: 3px 2px 0; }
  .view { height: 100dvh; display: flex; flex-direction: column; }
  .pic { flex: 1; min-height: 0; display: flex; align-items: center; justify-content: center; } .pic img { max-width: 100%; max-height: 100%; background-size: cover; object-fit: contain; }
  .under { display: flex; align-items: center; justify-content: space-between; padding: 12px 8px calc(16px + env(safe-area-inset-bottom)); }
  .say { display: flex; border: 1px solid var(--line); border-radius: 27px; } .say button { width: 64px; height: 52px; display: grid; place-items: center; background: none; border: 0; } .yes { color: #5fbf7a; } .no { color: #e07a72; }
  .ask p { flex: 1 1 100%; } .ask .btn { flex: 1; } .danger { color: #e07a72; }
</style>

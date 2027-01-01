<script lang="ts">
  import { untrack } from "svelte";
  // A version: watched while it is developed, then looked at and taken away.
  import { away, canShare, oneByOne, save, send, share, waits, zip } from "./away.svelte";
  import { call, count, day, megabytes, pic, src, wait, type Photo, type Print, type Roll, type Version } from "./api";
  import Icon from "./Icon.svelte";
  import Num from "./Num.svelte";
  import { back, go, link, push } from "./route.svelte";
  import { inTelegram } from "./telegram";
  let { id, n }: { id: string; n: number } = $props();
  let roll = $state<(Omit<Roll, "photos"> & { photos: Photo[] }) | null>(null);
  let v = $state<Version | null>(null);
  let error = $state("");
  let choosing = $state(false), chosen = $state<Record<string, true>>({});
  let shown = $state("");
  // what was waiting when one came here is developed before one's eyes
  let waited = $state<Record<string, true>>({});

  async function follow(alive: () => boolean) {
    for (;;) {
      try {
        const was = v?.done;
        if (!roll || was === false) roll = await call("GET", `/api/rolls/${id}`);
        const now = await call<Version>("GET", `/api/rolls/${id}/versions/${n}`);
        if (!alive()) return;
        for (const p of now.prints) if (p.state === "wait") waited[p.id] = true;
        v = now;
        error = "";
        if (now.done) return void (was === false && (roll = await call("GET", `/api/rolls/${id}`)));
      } catch (e) { error = (e as Error).message; }
      await wait(document.hidden ? 3000 : 900);
      if (!alive()) return;
    }
  }
  $effect(() => {
    void `${id} ${n}`;
    let on = true;
    untrack(() => {
      v = null; choosing = false; chosen = {}; waited = {};
      follow(() => on);
    });
    const pop = () => ((shown = ""), (choosing = false), (chosen = {}));
    addEventListener("popstate", pop);
    return () => ((on = false), removeEventListener("popstate", pop));
  });
  const prints = $derived(v?.prints ?? []);
  const ready = $derived(prints.filter((p) => p.state === "done"));
  const bad = $derived(prints.filter((p) => p.state === "bad").length);
  const pick = $derived(choosing ? prints.filter((p) => chosen[p.id]) : ready);
  const size = $derived(pick.reduce((s, p) => s + p.size, 0));
  const at = $derived(prints.findIndex((p) => p.id === shown));
  const rev = (p: Print) => roll?.photos.find((x) => x.id === p.photo)?.rev ?? 0;
  const small = (p: Print) => (p.state === "done" ? pic(`/api/prints/${p.id}/s`) : src(p.photo, "s", rev(p)));
  function tap(p: Print) {
    if (choosing) return void (chosen[p.id] ? delete chosen[p.id] : (chosen[p.id] = true));
    if (p.state !== "done") return;
    shown = p.id;
    push();
  }
  function choose() { choosing = true; push(); }
  const turn = (d: number) => { const p = prints[at + d]; if (p?.state === "done") shown = p.id; };
  async function stop() { try { await call("DELETE", `/api/rolls/${id}/develop`); go(`/r/${id}`, true); } catch (e) { error = (e as Error).message; } }
  async function again() { try { await call("POST", `/api/rolls/${id}/versions/${n}/again`); } catch (e) { error = (e as Error).message; } }
  let x0 = NaN;
  const down = (e: TouchEvent) => (x0 = e.touches.length === 1 ? e.touches[0].clientX : NaN);
  const up = (e: TouchEvent) => { const d = e.changedTouches[0].clientX - x0; if (Math.abs(d) > 50) turn(d < 0 ? 1 : -1); };
  const keys = (e: KeyboardEvent) => { if (at < 0) return; if (e.key === "ArrowLeft") turn(-1); else if (e.key === "ArrowRight") turn(1); else if (e.key === "Escape") back(""); };
</script>

<svelte:window onkeydown={keys} />

<header>
  {#if choosing}<button class="ic" aria-label="Stop choosing" onclick={() => back("")}><Icon name="cross" /></button><b class="title">{pick.length} selected</b><button class="text" onclick={() => { const all = pick.length < ready.length; chosen = all ? Object.fromEntries(ready.map((p) => [p.id, true as const])) : {}; }}>{pick.length < ready.length ? "All" : "None"}</button>
  {:else}
    {#if !inTelegram}<button class="ic" aria-label="Back to the rolls" onclick={() => back("/")}><Icon name="back" /></button>{/if}
    <span class="title"><b>{roll?.name ?? ""}</b><small>Version {n}{#if v?.at}, {day(v.at)}{/if}</small></span>
    {#if v?.done}<button class="text" onclick={choose}>Select</button>{/if}
  {/if}
</header>
<main>
  {#if error}<p class="note" role="alert">{error}</p>{/if}
  {#if !choosing && roll}
    <nav class="tabs" aria-label="Versions">
      <a href="/r/{id}" onclick={link(`/r/${id}`)}>{#if roll.changed.length}Now, {roll.changed.length} changed{:else}Edit{/if}</a>
      {#if v && !v.done}<a class="on" aria-current="page" href="/r/{id}/v/{n}">Developing</a>{/if}
      {#each roll.versions as x (x.n)}<a class={{ on: x.n === n }} aria-current={x.n === n ? "page" : undefined} href="/r/{id}/v/{x.n}" onclick={link(`/r/${id}/v/${x.n}`)}>Version {x.n}</a>{/each}
    </nav>
  {/if}
  {#if v && !v.done}
    <div class="say" role="status"><h1>{bad && ready.length + bad === prints.length ? `${count(bad, "photo")} did not come out` : `Developing ${Math.min(ready.length + 1, prints.length)} of ${prints.length}`}</h1><p>{bad && ready.length + bad === prints.length ? "The rest is ready. Try these again." : "You can close c41: it goes on by itself."}</p></div>
  {/if}
  <div class="grid">
    {#each prints as p, k (p.id)}
      <button class="tile" onclick={() => tap(p)} aria-label="Frame {k + 1}" aria-pressed={choosing ? !!chosen[p.id] : undefined}>
        <span class={["cell", p.state !== "done" && "neg", chosen[p.id] && "sel"]}><img src={small(p)} alt="" loading="lazy" />{#if p.state === "done" && waited[p.id]}<i class="dev neg"><img src={src(p.photo, "s", rev(p))} alt="" /></i>{/if}{#if choosing}<i class={["box", chosen[p.id] && "yes"]}>{#if chosen[p.id]}<Icon name="tick" size={18} bold />{/if}</i>{/if}</span>
        <span class="edge"><Num n={k + 1} />{#if p.state === "bad"}failed{/if}</span>
      </button>
    {/each}
  </div>
</main>
{#if v && !v.done}
  <footer><button class="btn" onclick={stop}>Stop</button>{#if bad && ready.length + bad === prints.length}<button class="btn main" onclick={again}>Try again</button>{/if}</footer>
{:else if v}
  <footer class="acts">
    {#if pick.length && oneByOne(pick.length)}<button class="item" disabled={away.busy} onclick={() => save(pick)}><Icon name="down" /><span>Save to this device</span><small>{count(pick.length, "photo")}</small></button>{/if}
    {#if canShare(pick)}<button class="item" disabled={away.busy} onclick={() => share(pick, true)}><Icon name="share" /><span>Share</span><small class={{ warm: waits(pick) }}>{waits(pick) ? "ready, press once more" : "to another app"}</small></button>{/if}
    <button class="item" disabled={away.busy || !pick.length} onclick={() => send(pick)}><Icon name="send" /><span>Send to Telegram</span><small>as files</small></button>
    {#if pick.length !== 1}<button class="item" disabled={away.busy || !pick.length} onclick={() => zip(pick)}><Icon name="zip" /><span>Download as ZIP</span><small>{pick.length ? megabytes(size) : ""}</small></button>{/if}
  </footer>
{/if}
{#if away.say}<div class="toast" role="status">{away.say}</div>{/if}

{#if at >= 0}
  {const p = $derived(prints[at])}
  <div class="view" role="dialog" aria-label="Frame {at + 1}">
    <div class="top">{#if !inTelegram}<button class="ic" aria-label="Close" onclick={() => back("")}><Icon name="cross" /></button>{/if}<span class="title small"><Num n={at + 1} /> {p.width} × {p.height}</span><button class="ic" aria-label="Save to this device" disabled={away.busy} onclick={() => save([p])}><Icon name="down" /></button>{#if canShare([p])}<button class="ic" aria-label="Share" disabled={away.busy} onclick={() => share([p])}><Icon name="share" /></button>{/if}<button class="ic" aria-label="Send to Telegram" disabled={away.busy} onclick={() => send([p])}><Icon name="send" /></button></div>
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="pic" ontouchstart={down} ontouchend={up}>{#key p.id}<img src={pic(`/api/prints/${p.id}/m`)} alt="Frame {at + 1}, {p.name}" style:background-image="url({pic(`/api/prints/${p.id}/s`)})" style:aspect-ratio="{p.width}/{p.height}" />{/key}</div>
    <div class="top between"><button class="ic" aria-label="The frame before" disabled={at === 0} onclick={() => turn(-1)}><Icon name="back" /></button><button class="ic" aria-label="The next frame" disabled={at === prints.length - 1} onclick={() => turn(1)}><Icon name="next" /></button></div>
  </div>
{/if}

<style>
  .title b { display: block; font-size: 16px; line-height: 20px; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; } .title small { font-size: 13px; line-height: 17px; font-weight: 400; color: var(--dim); }
  .say { padding: 4px 16px 14px; } .say h1 { font-size: 26px; } .say p { color: var(--dim); }
  .item small.warm { color: var(--acc); }
  .tile { display: block; min-width: 0; padding: 0; border: 0; background: none; text-align: left; }
  .sel { outline: 3px solid var(--acc); outline-offset: -3px; } .cell.sel img { opacity: .8; }
  .box { position: absolute; right: 8px; top: 8px; width: 28px; height: 28px; border-radius: 14px; display: grid; place-items: center; border: 2px solid var(--fg); background: rgba(0, 0, 0, .45); } .box.yes { background: var(--acc); border-color: var(--acc); color: var(--on-acc); }
  /* the negative goes away from left to right */
  .dev { position: absolute; inset: 0; clip-path: inset(0 0 0 100%); animation: dev 1.1s ease-out; } @keyframes dev { from { clip-path: inset(0); } }
  .acts { display: block; padding: 0 0 calc(12px + env(safe-area-inset-bottom)); border: 0; }
  .view { position: fixed; inset: 0; z-index: 30; background: #000; display: flex; flex-direction: column; } .top { display: flex; align-items: center; min-height: 56px; padding: 0 8px; } .between { justify-content: space-between; padding-bottom: env(safe-area-inset-bottom); }
  .pic { flex: 1; min-height: 0; display: grid; place-items: center; } .pic img { max-width: 100%; max-height: 100%; min-height: 0; background-size: cover; object-fit: contain; }
</style>

<script lang="ts">
  // A roll as it stands now: loading, choosing, editing, and the way to its next version.
  import { ask, call, count, frameOf, src, type Photo, type Roll } from "./api";
  import { ready, roomy } from "./app.svelte";
  import Editor from "./ed/Editor.svelte";
  import { families, isPlain, lookName, normalize, NO_EDIT, ownAfter, settingsOf, styleKey, styles, turned, withSettings, type Edit } from "./ed/edit";
  import Sheet from "./ed/Sheet.svelte";
  import type { Frame, Step } from "./ed/types";
  import Icon from "./Icon.svelte";
  import { active, clear, load, loading, onLanded } from "./load.svelte";
  import Looks, { type Choice } from "./Looks.svelte";
  import Num from "./Num.svelte";
  import { back, go, link, push } from "./route.svelte";
  import { keep as keepOf, over as overlay, save, saves, settled } from "./saves.svelte";
  import { forgetPictures } from "./store";
  import { inTelegram } from "./telegram";
  let { id, photo }: { id: string; photo: string } = $props();
  let roll = $state<Roll | null>(null);
  let error = $state(""), old = $state(false);
  let asking = $state<"" | "develop" | "delete" | "more">("");
  let busy = $state(false);
  // choosing photos for something done to all of them
  let choosing = $state(false), chosen = $state<Record<string, true>>({});
  let sheet = $state<"" | "roll" | "chosen">("");
  async function show() {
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
  let alive = true;
  const online = () => old && show();
  $effect(() => {
    show().then(() => ready(() => (roomy() ? (roll?.photos ?? []).map((p) => src(p.id, "m")) : []), () => alive));
    addEventListener("online", online);
    return () => ((alive = false), removeEventListener("online", online));
  });

  const all = $derived(loading.items[id] ?? []);
  const items = $derived(all.filter((i) => i.state !== "skip"));
  const skipped = $derived(all.filter((i) => i.state === "skip"));
  const raw = $derived(skipped.every((i) => /\.(raw|raf|arw|cr[23]|nef|orf|rw2)$/i.test(i.name)));
  const over = $derived(all.length > 0 && !active(id));
  const done = $derived(items.filter((i) => i.state === "done").length);
  const bad = $derived(items.filter((i) => i.state === "bad"));
  const share = $derived(items.reduce((s, i) => s + i.sent, 0) / Math.max(1, items.reduce((s, i) => s + i.size, 0)));
  onLanded((r, p) => {
    if (r !== id || !roll) return;
    const was = roll.photos.find((x) => x.id === p.id);
    // the other half of a pair: the photo that is here is made from the DNG now
    if (was) [was.name, was.w, was.h] = [p.name, p.width, p.height];
    else roll.photos.push(frameOf(p));
  });
  // all landed: the server's order, by the time they were taken
  $effect(() => { if (over) settled().then(show).then(() => !bad.length && !skipped.length && clear(id)); });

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

  // --- looks ---
  const lookKey = $derived(styleKey(roll?.look ?? null));
  const worn = $derived(styles(photos.map((p) => ({ id: p.id, flag: p.keep ? 0 : -1, edit: p.edit, since: p.since }))));
  const wearing = $derived(photos.filter((p) => !p.own).length);
  // shown on a photo that has no edit yet, the first one
  const model = $derived(photos.find((p) => p.keep && !p.own) ?? photos[0]);
  let used = $state.raw<{ edit: Edit; at: string; photos: number }[]>([]);
  call<typeof used>("GET", "/api/looks").then((l) => (used = l), () => {});
  // of what was used before: one of each kind, the one most photos wear, without what this roll has
  const before = $derived(families(used.map((u, k) => ({ key: styleKey(u.edit)!, edit: normalize(u.edit), ids: Array(u.photos).fill(""), since: String(k).padStart(3, "0") })))
    .map((f) => f.variants.reduce((a, b) => (b.ids.length > a.ids.length ? b : a)))
    .filter((s) => s.key !== lookKey && !worn.some((w) => w.key === s.key))
    .slice(0, 4).map((s): Choice => ({ edit: s.edit, since: null })));
  const here = $derived<Choice[]>([
    { edit: null, since: null },
    ...(roll?.look && !worn.some((w) => w.key === lookKey) ? [{ edit: normalize(roll.look), since: roll.lookSince }] : []),
    ...worn.map((s) => ({ edit: s.edit, since: s.since, photos: s.ids.length })),
  ]);
  const LATER = "no-look";
  let later = $state((() => { try { return localStorage.getItem(LATER) === id; } catch { return false; } })());
  const notNow = () => { later = true; try { localStorage.setItem(LATER, id); } catch {} };
  const offer = $derived(!!roll && !later && !lookKey && !worn.length && !!model && before.length > 0);

  let said = $state<{ text: string; undo?: () => void } | null>(null);
  let clock: ReturnType<typeof setTimeout>;
  function say(text: string, undo?: () => void) {
    clearTimeout(clock);
    said = { text, undo };
    clock = setTimeout(() => (said = null), 8000);
  }
  const shut = () => void (sheet && back(""));
  async function dress(look: Edit | null, since: string | null, again = false) {
    if (!roll || busy) return;
    const was = { look: $state.snapshot(roll.look) as Edit | null, since: roll.lookSince };
    shut();
    if (!navigator.onLine) return say("No connection. The look of the roll is changed on the server.");
    busy = true;
    say("Changing the roll…");
    try {
      await settled();
      const { photos: n } = await call<{ photos: number }>("PUT", `/api/rolls/${id}/look`, { look, since: look ? (since ?? new Date().toISOString()) : null });
      await show();
      if (again) say("The look from before is back.");
      else say(look ? `${count(n, "photo")} changed into it.` : "The roll has no look of its own.", () => dress(was.look, was.since, true));
    } catch (e) { say((e as Error).message); }
    busy = false;
  }
  /** An edit for one photo from outside the editor: a step of its history like any other. */
  function give(p: Frame, e: Edit, since: string | null, label: string) {
    const was = $state.snapshot(p.edit) as Edit | null, now = normalize(e);
    if (JSON.stringify(normalize(was)) === JSON.stringify(now)) return;
    p.own = ownAfter(p.own, was, now, $state.snapshot(roll?.look ?? null) as Edit | null);
    p.since = since;
    p.edit = now;
    touched[p.id] = true;
    save(p, now, label);
  }
  const picked = $derived(photos.filter((p) => chosen[p.id]));
  const editOf = (p: Frame) => normalize($state.snapshot(p.edit) as Edit | null);
  const turnAll = (d: 1 | 3) => picked.forEach((p) => give(p, turned(editOf(p), d), p.since, d === 1 ? "Rotate right" : "Rotate left"));
  function wear(c: Choice) {
    shut();
    const was = picked.map((p) => ({ p, edit: editOf(p), since: p.since }));
    const since = c.edit ? (c.since ?? new Date().toISOString()) : null;
    for (const p of picked) give(p, withSettings(editOf(p), c.edit ?? NO_EDIT), since, c.edit ? "Look" : "Look off");
    say(`${count(was.length, "photo")} changed.`, () => { for (const w of was) give(w.p, w.edit, w.since, "Undo"); said = null; });
  }
  function keepAll() {
    const keep = picked.every((p) => !p.keep);
    for (const p of picked) decide(p, keep);
  }
  const choose = () => ((choosing = true), (chosen = {}), push());
  // Back closes what is on top first
  const pop = () => (sheet ? (sheet = "") : (choosing = false));
  const lift = (s: "roll" | "chosen") => ((said = null), (sheet = s), push());
  $effect(() => (addEventListener("popstate", pop), () => removeEventListener("popstate", pop)));

  const history = (p: string) => settled().then(() => call<Step[]>("GET", `/api/photos/${p}/steps`));
  function leave() {
    back(`/r/${id}`);
    settled().then(show).then(() => (touched = {}));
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
  {#if choosing}
    <button class="ic" aria-label="Stop selecting" onclick={() => back("")}><Icon name="cross" /></button><b class="title">{picked.length} selected</b>
    <button class="text" onclick={() => (chosen = picked.length < photos.length ? Object.fromEntries(photos.map((p) => [p.id, true as const])) : {})}>{picked.length < photos.length ? "All" : "None"}</button>
  {:else}
    {#if !inTelegram}<button class="ic" aria-label="Back to the rolls" onclick={() => back("/")}><Icon name="back" /></button>{/if}
    <span class="title"><b>{roll?.name ?? ""}</b>{#if roll}<small>{count(photos.length, "photo")}{#if kept < photos.length}, {kept} kept{/if}</small>{/if}</span>
    {#if photos.length}<button class="text" onclick={choose}>Select</button>{/if}
    <label class="ic" title="Load more photos"><Icon name="plus" /><input type="file" multiple accept="image/*" aria-label="Load more photos" onchange={more} /></label>
    <button class="ic" aria-label="Name and delete" aria-expanded={asking === "more"} onclick={() => (asking = asking === "more" ? "" : "more")}><Icon name="more" /></button>
  {/if}
</header>
<main>
  {#if asking === "more" && roll}<label class="name">Name of the roll<input type="text" maxlength="120" value={roll.name} onchange={rename} autocomplete="off" /></label><button class="item" onclick={() => (asking = "delete")}><Icon name="bin" size={22} /><span>Delete the roll</span><small></small></button>{/if}
  {#if old && !error && !saves.error}<p class="note" role="status">No connection. You can edit what this device remembers; edits go out when it is back.</p>{/if}
  {#if error || saves.error}<p class="note" role="alert">{error || saves.error} {#if error}<button class="link" onclick={show}>Try again</button>{/if}</p>{/if}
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
  {#if skipped.length}<p class="note" role="status"><b>{count(skipped.length, raw ? "RAW file" : "file")} left on your device</b><br />c41 takes JPEG, and DNG from a phone.{#if over && !bad.length} <br /><button class="link" onclick={() => clear(id)}>Close</button>{/if}</p>{/if}
  {#if bad.length}<div class="note" role="alert"><b>{count(bad.length, "file")} did not load</b>{#each bad as b (b.key)}<br />{b.name}: {b.error}{/each}{#if over} <br /><button class="link" onclick={() => clear(id)}>Close</button>{/if}</div>{/if}
  {#if roll && !photos.length && !all.length}<p class="note">This roll is empty. Load photos with the plus above.</p>{/if}
  {#if offer && model && !choosing}
    <section class="offer"><div class="otop"><h2>Begin with a look you used before?</h2><button class="text" onclick={notNow}>Not now</button></div><Looks frame={model} list={before} pick={(c) => dress(c.edit, null)} /><p>The whole roll wears it, photos still loading too. What you edit by hand keeps its own.</p></section>
  {:else if roll && photos.length && !choosing && (lookKey || worn.length)}
    <button class="item" disabled={busy} onclick={() => lift("roll")}><Icon name="roll" size={22} /><span>Look of the roll</span><small>{lookKey ? `${roll.look?.look ? lookName(roll.look.look.key) : "No filter"}, ${count(wearing, "photo")}` : "choose"}</small></button>
  {/if}
  <div class="grid">
    {#each photos as p, k (p.id)}
      {#snippet tile()}<span class={["cell", !p.keep && "out", choosing && chosen[p.id] && "sel"]} data-id={p.id}><img src={src(p.id, "s", p.rev)} alt="" loading="lazy" />{#if choosing}<i class={["box", chosen[p.id] && "yes"]}>{#if chosen[p.id]}<Icon name="tick" size={18} bold />{/if}</i>{/if}</span><span class="edge"><span class="num2"><Num n={k + 1} />{#if /\.dng$/i.test(p.name)}<b>RAW</b>{/if}</span>{#if !p.keep}left out{:else if roll?.version && changed.has(p.id)}<span class="warm">new</span>{:else if p.own || (!lookKey && !isPlain(p.edit))}edited{:else if lookKey}<span class="faint">roll</span>{/if}</span>{/snippet}
      {#if choosing}<button class="tile" aria-label="Frame {k + 1}" aria-pressed={!!chosen[p.id]} onclick={() => (chosen[p.id] ? delete chosen[p.id] : (chosen[p.id] = true))}>{@render tile()}</button>
      {:else}<a href="/r/{id}/{p.id}" onclick={link(`/r/${id}/${p.id}`)} aria-label="Frame {k + 1}{p.keep ? '' : ', left out'}">{@render tile()}</a>{/if}
    {/each}
  </div>
</main>
{#if choosing}
  <footer class="many"><button class="ic" aria-label="Rotate left" disabled={!picked.length} onclick={() => turnAll(3)}><Icon name="turnl" /></button><button class="ic" aria-label="Rotate right" disabled={!picked.length} onclick={() => turnAll(1)}><Icon name="turnr" /></button><button class="text" disabled={!picked.length} onclick={() => lift("chosen")}>Look</button><button class="text" disabled={!picked.length} onclick={keepAll}>{picked.length && picked.every((p) => !p.keep) ? "Keep" : "Leave out"}</button></footer>
{:else if asking === "delete"}
  <footer><p role="alert">Delete this roll with {photos.length === 1 ? "its photo" : `all ${photos.length} photos`}? The originals in c41 and the finished photos go too.</p><button class="btn" onclick={() => (asking = "")}>Keep it</button><button class="btn danger" onclick={remove}>Delete</button></footer>
{:else if asking === "develop" && roll}
  <footer><div class="ask"><h1>Develop {count(kept, "photo")}?</h1><p>{roll.version ? `Only what has changed is made again. Version ${roll.version} stays as it is.` : "Your edits go into finished JPEGs, full size, and become version 1. You can go on editing after that and develop again."} The place where a photo was taken is not written into it.</p></div><button class="btn" onclick={() => (asking = "")}>Not yet</button><button class="btn main" disabled={busy} onclick={develop}>Develop</button></footer>
{:else if roll && kept && !roll.going && (!roll.version || changed.size)}
  <footer><button class="btn main" disabled={items.length > 0 && !over} onclick={() => (asking = "develop")}>{roll.version ? `Develop version ${Math.max(...roll.versions.map((v) => v.n)) + 1}` : `Develop ${kept}`}</button></footer>
{/if}

<Sheet open={sheet !== "" && !!model} close={shut} title={sheet === "roll" ? "Look of the roll" : `Look for ${count(picked.length, "photo")}`}>
  {#if model}
    <p class="why">{sheet === "roll" ? `On ${count(wearing, "photo")} without an edit of their own. What you edited by hand stays.` : "Turns and crops stay."}</p>
    {#key sheet}<Looks frame={sheet === "chosen" ? (picked[0] ?? model) : model} list={here} now={sheet === "roll" ? (lookKey ?? "") : null} roll={lookKey} pick={(c) => (sheet === "roll" ? dress(c.edit, c.since) : wear(c))} />
    {#if before.length}<h2 class="used">Used before</h2><Looks frame={sheet === "chosen" ? (picked[0] ?? model) : model} list={before} pick={(c) => (sheet === "roll" ? dress(c.edit, null) : wear(c))} />{/if}{/key}
  {/if}
</Sheet>
{#if said}<div class={["toast act", open && "high"]} role="status">{said.text}{#if said.undo}<button class="link" onclick={said.undo}>Undo</button>{/if}</div>{/if}

{#if open}<Editor look={roll?.look ? normalize(roll.look) : null} lookSince={roll?.lookSince} {dress} frame={open} list={photos} move={(f) => go(`/r/${id}/${f.id}`, true)} close={leave} {decide} save={(f, e, l) => ((touched[f.id] = true), save(f, e, l))} {history} />{/if}

<style>
  .num2 { display: inline-flex; align-items: center; gap: 6px; } .num2 b { font-size: 11px; font-weight: 600; color: var(--fg); }
  h2 { margin: 0; font-size: 17px; font-weight: 600; line-height: 1.3; } .used { padding: 20px 0 10px; } .why { font-size: 15px; color: var(--dim); padding-bottom: 14px; }
  .offer { padding: 12px 16px 16px; border-top: 1px solid var(--hair); } .otop { display: flex; align-items: center; justify-content: space-between; gap: 8px; } .otop .text { flex: none; padding: 0; } .offer p { font-size: 14px; color: var(--dim); padding-top: 10px; } .offer :global(.looks) { grid-template-columns: repeat(4, 1fr); max-width: 520px; }
  .tile { display: block; min-width: 0; padding: 0; border: 0; background: none; text-align: left; } .faint { color: var(--faint); }
  .sel { outline: 3px solid var(--acc); outline-offset: -3px; } .box { position: absolute; right: 8px; top: 8px; width: 28px; height: 28px; border-radius: 14px; display: grid; place-items: center; border: 2px solid var(--fg); background: rgba(0, 0, 0, .45); } .box.yes { background: var(--acc); border-color: var(--acc); color: var(--on-acc); }
  .many { justify-content: space-around; padding-top: 6px; } .many .text { color: var(--fg); } .many :disabled { opacity: .3; }
  .toast.high { bottom: auto; top: calc(66px + env(safe-area-inset-top)); }
  .act { display: flex; align-items: center; gap: 16px; width: max-content; } .act .link { padding: 6px 0; font-weight: 600; }
  .title b { display: block; font-size: 16px; line-height: 20px; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; } .title small { font-size: 13px; line-height: 17px; font-weight: 400; color: var(--dim); }
  label.ic { position: relative; cursor: pointer; } label.ic input { position: absolute; inset: 0; width: 100%; opacity: 0; cursor: pointer; font-size: 0; } label.ic:focus-within { outline: 2px solid var(--acc); }
  .name { display: block; padding: 8px 16px 16px; font-size: 14px; color: var(--dim); } .name input { display: block; width: 100%; height: 52px; margin-top: 6px; background: none; color: var(--fg); border: 1px solid var(--line); border-radius: 12px; padding: 0 14px; font: 500 17px var(--font); }
  .load { padding: 4px 16px 14px; } .load h1 { font-size: 22px; } .load p { font-size: 14px; color: var(--dim); } .bar { height: 4px; border-radius: 2px; background: var(--hair); margin: 10px 0 8px; overflow: hidden; } .bar div { height: 4px; background: var(--acc); transform-origin: left; transition: transform .2s; }
  .out { opacity: .35; } .warm { color: var(--acc); }
  footer p { flex: 1 1 100%; color: var(--dim); font-size: 15px; } .ask { flex: 1 1 100%; } .ask h1 { font-size: 22px; padding-bottom: 6px; } .danger { color: var(--rej); } .btn:disabled { opacity: .5; }
</style>

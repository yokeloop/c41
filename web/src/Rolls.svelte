<script lang="ts">
  import { ask, count, day, src, wait, type RollLine } from "./api";
  import { app, install, notNow } from "./app.svelte";
  import Icon from "./Icon.svelte";
  import Mark from "./Mark.svelte";
  import Num from "./Num.svelte";
  import { go, link } from "./route.svelte";
  let rolls = $state<RollLine[] | null>(null);
  let error = $state(""), old = $state(false);
  let here = true;
  async function look() {
    try {
      ({ data: rolls, kept: old } = await ask<RollLine[]>("GET", "/api/rolls"));
      error = "";
    } catch (e) { error = (e as Error).message; }
  }
  // a roll that is being developed is followed; the list is fresh when one comes back to it
  async function follow() {
    await look();
    while (here) {
      await wait(2000);
      if (here && !document.hidden && (old || rolls?.some((r) => r.going))) await look();
    }
  }
  const seen = () => !document.hidden && look();
  $effect(() => {
    follow();
    document.addEventListener("visibilitychange", seen);
    return () => ((here = false), document.removeEventListener("visibilitychange", seen));
  });
  const stand = (r: RollLine): [string, boolean] => (r.going ? ["Developing", true] : !r.photos ? ["Empty", false] : !r.version ? ["Not developed", true] : r.changed ? [`${r.changed} changed since version ${r.version}`, true] : [`Developed, version ${r.version}`, false]);
  const way = (r: RollLine) => (r.going ? `/r/${r.id}/v/${r.going}` : r.version && !r.changed ? `/r/${r.id}/v/${r.version}` : `/r/${r.id}`);
</script>

<header><span class="logo"><Mark /><b>c41</b></span><a class="ic" href="/account" aria-label="Account" onclick={link("/account")}><Icon name="user" /></a></header>
<main>
  <h1>Rolls</h1>
  {#if error}<p class="note" role="alert">{error} <button class="link" onclick={look}>Try again</button></p>{/if}
  {#if old && !error}<p class="note" role="status">No connection. These are the rolls this device remembers.</p>{/if}
  {#if app.ask && !app.later}<div class="put"><p><b>Install c41</b><br />It opens like an app, and the gallery can share photos into it.</p><button class="btn main" onclick={install}>Install</button><button class="text" onclick={notNow}>Not now</button></div>{/if}
  {#if rolls?.length === 0}<p class="note">A roll is a set of photos you edit and develop together. Load the first one.</p>{/if}
  {#each rolls ?? [] as r (r.id)}
    <a class="roll" href={way(r)} onclick={link(way(r))}>
      <span class="line"><b>{r.name}</b><span class={["state", stand(r)[1] && "warm"]}>{stand(r)[0]}</span></span>
      <span class="meta">{count(r.photos, "photo")}, {day(r.at)}</span>
      <span class="strip">{#each r.first as f, k (f.id)}<span class="one"><span class={["cell", !r.version && "neg"]}><img src={src(f.id, "s", f.rev)} alt="" loading="lazy" /></span><Num n={k + 1} /></span>{/each}</span>
    </a>
  {/each}
</main>
<footer><button class="btn main" onclick={() => go("/new")}><Icon name="plus" size={22} />New roll</button></footer>

<style>
  .put { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 8px; padding: 12px 16px; border-top: 1px solid var(--hair); } .put p { flex: 1 1 220px; font-size: 15px; line-height: 1.4; color: var(--dim); } .put b { color: var(--fg); font-weight: 600; } .put .btn { min-height: 48px; }
  .logo { display: flex; align-items: center; gap: 8px; } .logo b { font: 700 22px/1 var(--mono); }
  header { justify-content: space-between; padding: 0 8px 0 16px; }
  h1 { font-size: 30px; padding: 8px 16px 14px; }
  .roll { display: block; padding: 16px 0 14px 16px; border-top: 1px solid var(--hair); }
  .line { display: flex; flex-wrap: wrap; align-items: baseline; justify-content: space-between; gap: 0 12px; padding-right: 16px; }
  .line b { font-size: 18px; font-weight: 600; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .state { font-size: 14px; color: var(--dim); white-space: nowrap; } .warm { color: var(--acc); } .meta { display: block; font-size: 14px; color: var(--dim); padding-bottom: 10px; }
  .strip { display: flex; gap: 4px; overflow: hidden; } .one { flex: none; width: 84px; }
</style>

<script lang="ts">
  import { call, count, src, type RollLine } from "./api";
  import Icon from "./Icon.svelte";
  import Mark from "./Mark.svelte";
  import Num from "./Num.svelte";
  import { go } from "./route.svelte";
  import { inTelegram } from "./telegram";
  let { leave }: { leave: () => void } = $props();
  let rolls = $state<RollLine[] | null>(null);
  let error = $state("");
  const look = () => call<RollLine[]>("GET", "/api/rolls").then((r) => ((rolls = r), (error = "")), (e) => (error = e.message));
  look();
  const day = (at: number) => new Date(at * 1000).toLocaleDateString("en-GB", { day: "numeric", month: "long", year: new Date(at * 1000).getFullYear() === new Date().getFullYear() ? undefined : "numeric" });
  const href = (e: MouseEvent, p: string) => (e.metaKey || e.ctrlKey ? undefined : (e.preventDefault(), go(p)));
</script>

<header><span class="logo"><Mark /><b>c41</b></span>{#if !inTelegram}<button class="text" onclick={leave}>Sign out</button>{/if}</header>
<main>
  <h1>Rolls</h1>
  {#if error}<p class="note" role="alert">{error} <button class="link" onclick={look}>Try again</button></p>{/if}
  {#if rolls?.length === 0}<p class="note">A roll is a set of photos you edit and develop together. Load the first one.</p>{/if}
  {#each rolls ?? [] as r (r.id)}
    <a class="roll" href="/r/{r.id}" onclick={(e) => href(e, `/r/${r.id}`)}>
      <span class="line"><b>{r.name}</b><span class="state">{r.photos ? "Not developed" : "Empty"}</span></span>
      <span class="meta">{count(r.photos, "photo")}, {day(r.at)}</span>
      <span class="strip">{#each r.first as id, k (id)}<span class="cell"><span class="neg"><img src={src(id, "s")} alt="" loading="lazy" /></span><Num n={k + 1} /></span>{/each}</span>
    </a>
  {/each}
</main>
<footer><button class="btn main" onclick={() => go("/new")}><Icon name="plus" size={22} />New roll</button></footer>

<style>
  .logo { display: flex; align-items: center; gap: 8px; } .logo b { font: 700 22px/1 var(--mono); }
  header { justify-content: space-between; padding: 0 8px 0 16px; }
  h1 { font-size: 30px; padding: 8px 16px 14px; }
  .roll { display: block; padding: 16px 0 14px 16px; border-top: 1px solid var(--hair); }
  .line { display: flex; align-items: baseline; justify-content: space-between; gap: 12px; padding-right: 16px; }
  .line b { font-size: 18px; font-weight: 600; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .state { font-size: 14px; color: var(--acc); white-space: nowrap; } .meta { display: block; font-size: 14px; color: var(--dim); padding-bottom: 10px; }
  .strip { display: flex; gap: 4px; overflow: hidden; } .cell { flex: none; width: 84px; }
  /* a roll that is not developed yet is a negative: turned over, under the orange of the film */
  .neg { display: block; position: relative; isolation: isolate; height: 105px; overflow: hidden; background: var(--hair); }
  .neg img { width: 100%; height: 100%; object-fit: cover; filter: invert(1) contrast(.8) brightness(1.05); display: block; }
  .neg::after { content: ""; position: absolute; inset: 0; background: #d9792f; mix-blend-mode: multiply; }
</style>

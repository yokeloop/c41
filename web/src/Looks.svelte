<script lang="ts">
  // Looks to choose from, each shown on a photo of the roll.
  import { describe, lookName, NO_EDIT, styleKey, type Edit } from "./ed/edit";
  import FilterTile from "./ed/FilterTile.svelte";
  import { looks, type LookInfo } from "./ed/looks";
  import { drawTiles } from "./ed/thumbs";
  import type { Frame } from "./ed/types";
  import { src } from "./api";
  export interface Choice { edit: Edit | null; since: string | null; photos?: number }
  let { frame, list, now = null, roll = null, pick }: { frame: Frame; list: Choice[]; /** what is worn */ now?: string | null; /** the look of the roll */ roll?: string | null; pick: (c: Choice) => void } = $props();
  let films = $state.raw<LookInfo[]>([]);
  looks().then((l) => (films = l));
  let seen = $state<Record<string, string>>({});
  const plain = (e: Edit | null): Edit => ({ ...NO_EDIT, ...(e ?? {}), turn: frame.edit?.turn ?? 0, angle: frame.edit?.angle ?? 0, crop: $state.snapshot(frame.edit?.crop ?? null) as Edit["crop"] });
  const keyOf = (c: Choice) => styleKey(c.edit) ?? "";
  const shown = $derived(`${frame.id} ${list.map(keyOf).join()}`);
  $effect(() => {
    void shown;
    let on = true;
    drawTiles($state.snapshot(frame) as Frame, list.map((c) => ({ key: keyOf(c), edit: plain(c.edit) })), (k, url) => (seen[k] = url), () => on, 200).catch(() => {});
    return () => (on = false);
  });
  const name = (e: Edit | null) => (!e ? "None" : e.look ? `${films.find((l) => l.key === e.look!.key)?.name ?? lookName(e.look.key)}${e.look.amount === 100 ? "" : ` ${e.look.amount}`}` : "No filter");
  const rest = (e: Edit | null) => (e ? describe(NO_EDIT, { ...e, look: null }).replace("No change", "") : "");
</script>

<div class="looks">
  {#each list as c (keyOf(c))}<FilterTile name={name(c.edit)} sub={rest(c.edit)} title={c.edit ? describe(NO_EDIT, c.edit) : "None"} src={seen[keyOf(c)] ?? src(frame.id, "s")} on={now !== null && keyOf(c) === now} badge={roll && keyOf(c) === roll ? "roll" : ""} count={c.photos} onclick={() => pick(c)} />{/each}
</div>

<style>
  .looks { display: grid; grid-template-columns: repeat(auto-fill, minmax(84px, 1fr)); gap: 14px 10px; --tile: 100%; padding: 2px; }
</style>

<script lang="ts">
  // The photos one walks through, the current one in the middle; what is left out is dim, an edited one has a dot.
  import { src } from "../api";
  import { isPlain } from "./edit";
  import type { Frame } from "./types";
  let { list, current, go, h = 72 }: { list: Frame[]; current: Frame; go: (f: Frame) => void; h?: number } = $props();
  let strip = $state<HTMLDivElement>();
  let first = true;
  $effect(() => {
    const el = strip?.querySelector<HTMLElement>(`[data-strip="${current.id}"]`);
    if (!strip || !el) return;
    strip.scrollTo({ left: el.offsetLeft - (strip.clientWidth - el.offsetWidth) / 2, behavior: first ? "instant" : "smooth" });
    first = false;
  });
</script>

<div class="strip" bind:this={strip} style:--h="{h}px" onwheel={(e) => !e.deltaX && ((e.currentTarget as HTMLElement).scrollLeft += e.deltaY)}>
  {#each list as f, i (f.id)}
    <button data-strip={f.id} class={["t", f.id === current.id && "on", !f.keep && "out"]} onclick={() => go(f)} aria-label="Frame {i + 1}">
      <img src={src(f.id, "s", f.rev)} alt="" loading="lazy" draggable="false" />
      {#if !isPlain(f.edit)}<span class="dot"></span>{/if}
    </button>
  {/each}
</div>

<style>
  .strip { position: relative; display: flex; gap: 4px; overflow-x: auto; scrollbar-width: none; padding: 4px 10px; }
  .strip::-webkit-scrollbar { display: none; }
  .t { position: relative; flex: none; height: var(--h); width: calc(var(--h) * .8); padding: 0; border: 0; border-radius: 4px; overflow: hidden; background: var(--hair); }
  img { display: block; width: 100%; height: 100%; object-fit: cover; }
  .out img { opacity: .3; }
  .t.on::after { content: ""; position: absolute; inset: 0; border-radius: 4px; box-shadow: inset 0 0 0 2px var(--acc); pointer-events: none; }
  .dot { position: absolute; right: 5px; top: 5px; width: 6px; height: 6px; border-radius: 50%; background: var(--acc); box-shadow: 0 0 2px #000; }
</style>

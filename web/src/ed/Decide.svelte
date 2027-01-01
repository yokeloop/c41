<script lang="ts">
  // Keep the photo in the roll or leave it out: one see-through bar over the picture.
  import { ICONS } from "./icons";
  let { keep, set }: { keep: boolean; set: (keep: boolean) => void } = $props();
</script>

{#snippet glyph(d: string)}<svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path {d} /></svg>{/snippet}

<div class="dec glass" role="group" aria-label="Keep or leave out">
  <button class={["x", !keep && "on"]} onclick={() => set(false)} aria-label="Leave this photo out (X)" title="Leave out (X)" aria-pressed={!keep}>{@render glyph(ICONS.cross)}</button>
  <button class={["p", keep && "on"]} onclick={() => set(true)} aria-label="Keep this photo (P)" title="Keep (P)" aria-pressed={keep}>{@render glyph(ICONS.tick)}</button>
</div>

<style>
  .dec { display: inline-flex; align-items: center; height: 54px; border-radius: 27px; }
  button { width: 56px; height: 52px; border: 0; padding: 0; background: none; display: grid; place-items: center; color: rgba(255, 255, 255, .75); touch-action: manipulation; }
  .x.on { color: var(--rej); } .p.on { color: var(--pick); }
  .on :global(path) { stroke-width: 3; }
</style>

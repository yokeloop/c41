<script lang="ts">
  // the number of a frame, as on the edge of a film
  let { n }: { n: number } = $props();
</script>

<span>{n}{#if n % 2}<svg width="7" height="8" viewBox="0 0 7 8" aria-hidden="true"><path d="M0 0l7 4-7 4z" fill="currentColor" /></svg>{/if}</span>

<style>span { font: 700 12px/16px var(--mono); color: var(--acc); } svg { margin-left: 6px; }</style>

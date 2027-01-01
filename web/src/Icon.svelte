<script lang="ts" module>
  const D = {
    back: "M15 5l-7 7 7 7", next: "M9 5l7 7-7 7", plus: "M12 5v14M5 12h14", cross: "M6 6l12 12M18 6L6 18", tick: "M5 12.5l4.5 4.5L19 7.5",
    phone: "M8 3h8a2 2 0 012 2v14a2 2 0 01-2 2H8a2 2 0 01-2-2V5a2 2 0 012-2zM11 18h2", card: "M7 3h7l4 4v13a1 1 0 01-1 1H7a1 1 0 01-1-1V4a1 1 0 011-1zM10 3v4M13 4v3", bin: "M5 7h14M10 7V4h4v3M7 7l1 13h8l1-13",
  };
</script>

<script lang="ts">
  let { name, size = 24, bold = false }: { name: keyof typeof D; size?: number; bold?: boolean } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width={bold ? 3 : 1.7} stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d={D[name]} /></svg>

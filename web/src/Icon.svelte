<script lang="ts" module>
  const D = {
    back: "M15 5l-7 7 7 7", next: "M9 5l7 7-7 7", plus: "M12 5v14M5 12h14", cross: "M6 6l12 12M18 6L6 18", tick: "M5 12.5l4.5 4.5L19 7.5",
    phone: "M8 3h8a2 2 0 012 2v14a2 2 0 01-2 2H8a2 2 0 01-2-2V5a2 2 0 012-2zM11 18h2", card: "M7 3h7l4 4v13a1 1 0 01-1 1H7a1 1 0 01-1-1V4a1 1 0 011-1zM10 3v4M13 4v3", roll: "M9 3.5a5.5 5.5 0 100 11 5.5 5.5 0 000-11zM15 9.5a5.5 5.5 0 110 11 5.5 5.5 0 010-11z", turnl: "M4 5v5h5M4.6 10a8 8 0 111.2 7.5", turnr: "M20 5v5h-5M19.4 10a8 8 0 10-1.2 7.5", share: "M12 15V4M8 7.5L12 3.5l4 4M6 11H5v9h14v-9h-1", send: "M21 4L3 11.5l6 2.3L19 6l-7.5 9 .5 5 3-3.5", down: "M12 4v11M7 11l5 5 5-5M5 20h14", zip: "M4 7l2-3h12l2 3v12a1 1 0 01-1 1H5a1 1 0 01-1-1zM4 8h16M12 11v5M9.5 14l2.5 2.5 2.5-2.5",
    user: "M12 4a4 4 0 100 8 4 4 0 000-8zM5 20a7 7 0 0114 0", pen: "M4 20l1-4L16 5l3 3L8 19zM14 7l3 3", more: "M5 12h.01M12 12h.01M19 12h.01", bin: "M5 7h14M10 7V4h4v3M7 7l1 13h8l1-13",
  };
</script>

<script lang="ts">
  let { name, size = 24, bold = false }: { name: keyof typeof D; size?: number; bold?: boolean } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width={bold ? 3 : 1.7} stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d={D[name]} /></svg>

<script lang="ts">
  import { call, Refusal, wait } from "./api";
  import Mark from "./Mark.svelte";
  import { inTelegram } from "./telegram";
  let { error, enter }: { error: string; enter: () => void } = $props();
  // in a browser: the page shows a number, the bot asks for the same one
  let door = $state<{ key: string; number: number; link: string } | null>(null);
  let say = $state("");
  let alive = true;
  $effect(() => () => void (alive = false));
  async function knock() {
    say = "";
    try {
      const d = (door = await call<{ key: string; number: number; link: string }>("POST", "/api/auth/door"));
      while (alive && door?.key === d.key) {
        await wait(1500);
        const r = await fetch("/api/auth/door/wait", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ key: d.key }) }).catch(() => null);
        if (r?.status === 204) return enter();
        if (r?.status === 410) { door = null; say = "That sign-in is over. Begin again."; return; }
      }
    } catch (e) { door = null; say = (e as Refusal).message; }
  }
</script>

<main class="door">
  {#if door}
    <div class="say"><p>Your number</p><div class="number">{door.number}</div><h1>Press the same number in the bot</h1><p>Open the bot, press Start, then choose {door.number}. This page goes on by itself. The number works for five minutes.</p></div>
    <div class="do"><a class="btn main" href={door.link} target="_blank" rel="noopener">Open the bot</a><button class="btn" onclick={() => (door = null)}>Cancel</button></div>
  {:else}
    <div class="say"><Mark size={104} /><h1>Load a roll.<br />Edit it. Develop it.</h1><p>Photos from your phone or a small camera, edited like film and saved back where you need them.</p></div>
    <div class="do">{#if error || say}<p role="alert" class="error">{error || say}</p>{/if}{#if inTelegram}<button class="btn main" onclick={enter}>Try again</button>{:else}<button class="btn main" onclick={knock}>Continue with Telegram</button><p class="fine">New here? The same button makes your account.</p>{/if}</div>
  {/if}
</main>

<style>
  .door { min-height: 100dvh; width: 100%; max-width: 480px; margin: 0 auto; padding: 24px 24px calc(28px + env(safe-area-inset-bottom)); display: flex; flex-direction: column; } p { color: var(--dim); }
  .say { flex: 1; display: flex; flex-direction: column; justify-content: center; gap: 20px; } .say h1 { font-size: 34px; } .say p { font-size: 17px; }
  .number { font: 700 112px/1 var(--mono); color: var(--acc); } .do { display: flex; flex-direction: column; gap: 12px; } .error { color: var(--fg); } .fine { font-size: 14px; }
</style>

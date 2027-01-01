<script lang="ts">
  import Mark from "./Mark.svelte";
  import { inTelegram, launchData } from "./telegram";

  type Me = { id: string; name: string };
  let me = $state<Me | null>(null);
  let waiting = $state(true);
  let error = $state("");

  async function look(): Promise<boolean> {
    const r = await fetch("/api/me");
    if (r.status === 401) return false;
    if (!r.ok) throw new Error();
    me = await r.json();
    return true;
  }
  async function enter() {
    waiting = true;
    error = "";
    try {
      if (await look()) return;
      if (!launchData) return;
      const r = await fetch("/api/auth/telegram", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ data: launchData }) });
      if (!r.ok) error = (await r.json()).error;
      else if (!(await look())) error = "The visit did not hold: cookies may be switched off.";
    } catch {
      error = "No connection to c41.";
    } finally {
      waiting = false;
    }
  }
  async function leave() {
    const r = await fetch("/api/auth/out", { method: "POST" }).catch(() => null);
    if (r?.ok) me = null;
  }
  enter();
</script>

{#if me}
  <header><span class="logo"><Mark /><b>c41</b></span><button class="out" onclick={leave}>Sign out</button></header>
  <main class="rolls">
    <h1>Rolls</h1>
    <p>Hello, {me.name}. There are no rolls yet: loading photos is the next part to be built.</p>
  </main>
{:else if !waiting}
  <main class="door">
    <div class="say">
      <Mark size={104} />
      <h1>Load a roll.<br />Edit it. Develop it.</h1>
      <p>Photos from your phone or a small camera, edited like film and saved back where you need them.</p>
    </div>
    <div class="do">
      {#if error}<p role="alert" class="error">{error}</p>{/if}
      {#if inTelegram}<button class="btn main" onclick={enter}>Try again</button>
      {:else}<a class="btn main" href="https://t.me/c41app">Open in Telegram</a>{/if}
    </div>
  </main>
{/if}

<style>
  header { display: flex; align-items: center; justify-content: space-between; height: 60px; padding: 0 16px; }
  .logo { display: flex; align-items: center; gap: 8px; } .logo b { font: 700 22px/1 var(--mono); }
  .out { min-height: 48px; border: 0; background: none; color: var(--dim); }
  .rolls { padding: 8px 16px; max-width: 640px; } .rolls h1 { font-size: 30px; padding-bottom: 12px; } p { color: var(--dim); }
  .door { min-height: 100dvh; max-width: 480px; margin: 0 auto; padding: 24px 24px calc(28px + env(safe-area-inset-bottom)); display: flex; flex-direction: column; }
  .say { flex: 1; display: flex; flex-direction: column; justify-content: center; gap: 20px; } .say h1 { font-size: 34px; } .say p { font-size: 17px; }
  .do { display: flex; flex-direction: column; gap: 12px; } .error { color: var(--fg); }
</style>

<script lang="ts">
  import { call, megabytes } from "./api";
  import { app, install } from "./app.svelte";
  import Icon from "./Icon.svelte";
  import { back, link } from "./route.svelte";
  import { inTelegram, outside } from "./telegram";
  let { gone }: { gone: () => void } = $props();
  let a = $state<{ name: string; room: number; used: number } | null>(null);
  let error = $state(""), asking = $state(false);
  call<{ name: string; room: number; used: number }>("GET", "/api/account").then((x) => (a = x), (e) => (error = e.message));
  const act = (method: string, path: string) => () => call(method, path).then(gone, (e) => (error = e.message));
</script>

<header>{#if !inTelegram}<button class="ic" aria-label="Back" onclick={() => back("/")}><Icon name="back" /></button>{/if}</header>
<main>
  <h1>Account</h1>
  {#if error}<p class="note" role="alert">{error}</p>{/if}
  {#if a}
    <p class="note">{a.name}, signed in through Telegram</p>
    <h2>Storage</h2>
    <div class="note"><div class="bar"><div style:width="{Math.min(100, (a.used / a.room) * 100)}%"></div></div>{megabytes(a.used)} of {megabytes(a.room)}, originals and finished photos</div>
    {#if app.ask}<button class="item" onclick={install}><span>Install c41</span><small>as an app</small></button>{:else if inTelegram}<button class="item" onclick={outside}><span>Open in the browser</span><small>to install as an app</small></button>{/if}
    {#if !inTelegram}<button class="item" onclick={act("POST", "/api/auth/out")}><span>Sign out</span><small></small></button>{/if}
    <button class="item" onclick={act("POST", "/api/auth/out-everywhere")}><span>Sign out on all devices</span><small></small></button>
    <a class="item" href="/about" onclick={link("/about")}><span>About and credits</span><Icon name="next" size={20} /></a>
    <a class="item" href="/privacy" onclick={link("/privacy")}><span>Privacy</span><Icon name="next" size={20} /></a>
    <button class="item danger" onclick={() => (asking = true)}><span>Delete the account</span><small></small></button>
  {/if}
</main>
{#if asking}<footer><p role="alert">Delete the account with all its rolls, originals and finished photos? Nothing can be brought back.</p><button class="btn" onclick={() => (asking = false)}>Keep it</button><button class="btn danger" onclick={act("DELETE", "/api/account")}>Delete</button></footer>{/if}

<style>
  h1 { font-size: 30px; padding: 4px 16px 8px; } h2 { margin: 0; font-size: 17px; font-weight: 600; padding: 12px 16px 10px; }
  .bar { height: 6px; border-radius: 3px; background: var(--hair); margin-bottom: 8px; overflow: hidden; } .bar div { height: 6px; background: var(--acc); }
  .danger { color: var(--rej); } footer p { flex: 1 1 100%; }
</style>

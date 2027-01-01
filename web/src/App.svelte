<script lang="ts">
  import About from "./About.svelte";
  import Account from "./Account.svelte";
  import Privacy from "./Privacy.svelte";
  import NewRoll from "./NewRoll.svelte";
  import Roll from "./Roll.svelte";
  import Rolls from "./Rolls.svelte";
  import SignIn from "./SignIn.svelte";
  import Version from "./Version.svelte";
  import { go, route } from "./route.svelte";
  import { launchData } from "./telegram";

  type Me = { id: string; name: string };
  let me = $state<Me | null>(null);
  let waiting = $state(true);
  let error = $state("");
  const path = $derived(route.path.split("/"));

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
  function gone() {
    me = null;
    go("/", true);
  }
  enter();
</script>

{#if me}
  {#if path[1] === "new"}<NewRoll />
  {:else if path[1] === "account"}<Account {gone} />
  {:else if path[1] === "about"}<About />
  {:else if path[1] === "privacy"}<Privacy />
  {:else if path[1] === "r" && path[2] && path[3] === "v"}<Version id={path[2]} n={Number(path[4])} />
  {:else if path[1] === "r" && path[2]}{#key path[2]}<Roll id={path[2]} photo={path[3] ?? ""} />{/key}
  {:else}<Rolls />{/if}
{:else if !waiting}
  {#if path[1] === "about"}<About />{:else if path[1] === "privacy"}<Privacy />{:else}<SignIn {error} {enter} />{/if}
{/if}

<script lang="ts">
  import { bare, call, type Refusal } from "./api";
  import About from "./About.svelte";
  import Account from "./Account.svelte";
  import Privacy from "./Privacy.svelte";
  import NewRoll from "./NewRoll.svelte";
  import Roll from "./Roll.svelte";
  import Rolls from "./Rolls.svelte";
  import SignIn from "./SignIn.svelte";
  import Version from "./Version.svelte";
  import Share from "./Share.svelte";
  import { films, stay } from "./app.svelte";
  import { resume as resumeLoading } from "./load.svelte";
  import { go, route } from "./route.svelte";
  import { forget, resume as resumeSaves } from "./saves.svelte";
  import { firstWindow, forgetAll, whose } from "./store";
  import { launchData } from "./telegram";

  type Me = { id: string; name: string };
  let me = $state<Me | null>(null);
  let waiting = $state(true);
  let error = $state("");
  const path = $derived(route.path.split("/"));

  async function look(): Promise<boolean> {
    try {
      const who = await call<Me>("GET", "/api/me");
      whose(who.id);
      // before any roll is shown: what was done here and the server has not heard
      if (await firstWindow()) await resumeSaves();
      me = who;
      resumeFiles();
      return true;
    } catch (e) {
      if ((e as Refusal).status === 401) return false;
      throw e;
    }
  }
  async function resumeFiles() {
    if (await firstWindow()) await resumeLoading();
    stay();
    films();
  }
  async function enter() {
    waiting = true;
    error = "";
    try {
      if (await look() || !launchData) return;
      await call("POST", "/api/auth/telegram", { data: launchData });
      if (await look()) return;
      // the cookie did not hold: the page keeps the key itself
      const k = await call<{ key: string; view: string }>("POST", "/api/auth/telegram", { data: launchData, bare: true });
      bare(k.key, k.view);
      if (!(await look())) error = "The visit did not hold. Close c41 and open it again.";
    } catch (e) {
      error = (e as Error).message;
    } finally {
      waiting = false;
    }
  }
  function gone() {
    bare("", "");
    forget();
    // a fresh page: nothing of this visit goes on in it
    forgetAll().finally(() => (launchData ? ((me = null), go("/", true)) : location.replace("/")));
  }
  enter();
</script>

{#if me}
  {#if path[1] === "new"}<NewRoll />
  {:else if path[1] === "share"}<Share />
  {:else if path[1] === "account"}<Account {gone} />
  {:else if path[1] === "about"}<About />
  {:else if path[1] === "privacy"}<Privacy />
  {:else if path[1] === "r" && path[2] && path[3] === "v"}<Version id={path[2]} n={Number(path[4])} />
  {:else if path[1] === "r" && path[2]}{#key path[2]}<Roll id={path[2]} photo={path[3] ?? ""} />{/key}
  {:else}<Rolls />{/if}
{:else if !waiting}
  {#if path[1] === "about"}<About />{:else if path[1] === "privacy"}<Privacy />{:else}<SignIn {error} {enter} />{/if}
{/if}

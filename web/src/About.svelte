<script lang="ts">
  import Icon from "./Icon.svelte";
  import Mark from "./Mark.svelte";
  import { back } from "./route.svelte";
  import { inTelegram } from "./telegram";
</script>

<header>{#if !inTelegram}<button class="ic" aria-label="Back" onclick={() => back("/account")}><Icon name="back" /></button>{/if}</header>
<main>
  <div class="head"><Mark size={64} /><h1>About c41</h1></div>
  <p>C-41 is the process that develops colour negative film. Here it does the same for the photos you load. c41 is free, and its source is open under the AGPL, version 3.</p>
  <p><a href="https://github.com/yokeloop/c41" target="_blank" rel="noopener">Source code</a></p>
  <h2>Films</h2>
  <p>Most of our films are built on the <a href="https://rawpedia.rawtherapee.com/Film_Simulation" target="_blank" rel="noopener">RawTherapee Film Simulation Collection</a> by Pat David, Pavlov Dmitry and Michael Ezra, licensed under <a href="https://creativecommons.org/licenses/by-sa/4.0/" target="_blank" rel="noopener">CC BY-SA 4.0</a>.</p>
  <p>The eleven films of the group Camera are by <a href="https://github.com/abpy/FujifilmCameraProfiles" target="_blank" rel="noopener">abpy</a>, under <a href="https://creativecommons.org/licenses/by-nc-sa/4.0/" target="_blank" rel="noopener">CC BY-NC-SA 4.0</a>: not for commercial use.</p>
  <p>We gave them names of our own, laid the tables out anew and made the larger ones smaller. What we changed stays under the same licences: <a href="https://github.com/yokeloop/c41/tree/main/web/public/films" target="_blank" rel="noopener">take the film tables</a>.</p>
  <p>Parts of the developing follow <a href="https://www.darktable.org" target="_blank" rel="noopener">darktable</a>, under the GPL, version 3.</p>
  <h2>Names</h2>
  <p>The names of our films describe a look. c41 is not connected with any maker of film or cameras.</p>
</main>

<style>
  main { max-width: 640px; padding: 4px 16px 32px; } .head { display: flex; align-items: center; gap: 14px; padding-bottom: 14px; } h1 { font-size: 30px; }
  h2 { margin: 0; font-size: 20px; font-weight: 600; padding: 16px 0 8px; } p { color: #cfcfcf; margin-bottom: 12px; } a { color: var(--acc); text-decoration: underline; text-underline-offset: 3px; }
</style>

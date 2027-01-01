<script lang="ts">
  import Icon from "./Icon.svelte";
  import { back } from "./route.svelte";
  import { inTelegram } from "./telegram";
</script>

<header>{#if !inTelegram}<button class="ic" aria-label="Back" onclick={() => back("/account")}><Icon name="back" /></button>{/if}</header>
<main>
  <h1>Privacy</h1>
  <p>1 January 2027. This is about the c41 at this address and its bot, @c41app.</p>
  <h2>What is kept</h2>
  <ul>
    <li>Your Telegram number (id) and name: they are your account. c41 does not ask for a phone number and does not get one.</li>
    <li>The photos you load, exactly as they came. What a camera wrote into them, such as the place, stays in these originals.</li>
    <li>Your edits and their history, your rolls and the finished photos.</li>
    <li>One cookie that keeps you signed in for 60 days. There are no others, no advertising and no counters of visits.</li>
    <li>In a browser and in the installed app: small copies of the photos you have looked at, and edits and files on their way, on your own device. Signing out removes them from it.</li>
  </ul>
  <h2>Who sees it</h2>
  <p>Only you, in the app. The person who runs the server can technically reach what lies on it. Photos are not handed to anybody, not used to train anything and not published. What goes through the chat with the bot also goes through Telegram, under its own rules.</p>
  <p>The place where a photo was taken is not written into finished photos. The date is.</p>
  <h2>How long</h2>
  <p>Until you delete it. A deleted roll takes its originals and finished photos along at once; “Delete the account” in Account does so with everything. Copies of the database, without photos, are made every hour and go away after two days.</p>
  <h2>Questions</h2>
  <p>Ask on <a href="https://github.com/yokeloop/c41/issues" target="_blank" rel="noopener">GitHub</a>. Everybody can read what is written there.</p>
</main>

<style>
  main { max-width: 640px; padding: 4px 16px 32px; } h1 { font-size: 30px; padding-bottom: 12px; } h2 { margin: 0; font-size: 20px; font-weight: 600; padding: 16px 0 8px; }
  p, li { color: #cfcfcf; margin: 0 0 12px; } ul { margin: 0; padding-left: 20px; } a { color: var(--acc); text-decoration: underline; text-underline-offset: 3px; }
</style>

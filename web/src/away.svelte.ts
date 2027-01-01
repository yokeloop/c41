// Taking finished photos away: a file, an archive, or the chat with the bot.
import { call, wait, type Print } from "./api";
import { download, inTelegram } from "./telegram";

export const away = $state({ say: "", busy: false });
let clock: ReturnType<typeof setTimeout>;
function say(t: string, ms = 5000) {
  clearTimeout(clock);
  away.say = t;
  if (ms) clock = setTimeout(() => (away.say = ""), ms);
}
async function doing(f: () => Promise<void>) {
  if (away.busy) return;
  away.busy = true;
  try { await f(); } catch (e) { say((e as Error).message); }
  away.busy = false;
}
const hand = matchMedia("(pointer: coarse)").matches;
/** Several photos one by one: a phone's browser puts each into the gallery. Telegram asks about every file, so there it is one archive. */
export const oneByOne = (n: number) => n === 1 || (hand && !inTelegram);

async function fetchLink(prints: string[], zip: boolean) {
  const { url, name } = await call<{ url: string; name: string }>("POST", "/api/links", { prints, zip });
  if (inTelegram) return download(url, name);
  const a = document.createElement("a");
  a.href = new URL(url).pathname;
  a.download = name;
  a.click();
}
export const save = (p: Print[]) => doing(async () => {
  for (const [i, x] of p.entries()) {
    if (p.length > 1) say(`Saving ${i + 1} of ${p.length}`, 0);
    await fetchLink([x.id], false);
    if (i < p.length - 1) await wait(700);
  }
  say(p.length > 1 ? `${p.length} photos are in your downloads.` : "", p.length > 1 ? 5000 : 1);
});
export const zip = (p: Print[]) => doing(() => fetchLink(p.map((x) => x.id), true));
export const send = (p: Print[]) => doing(async () => {
  say("Sending to the chat with the bot…", 0);
  const { id, photos } = await call<{ id: number; photos: number }>("POST", "/api/sends", { prints: p.map((x) => x.id) });
  for (;;) {
    await wait(1000);
    const s = await call<{ state: string; error: string | null }>("GET", `/api/sends/${id}`);
    if (s.state === "bad") throw new Error(`Telegram did not take them: ${s.error}`);
    if (s.state === "done") return say(photos === 1 ? "The photo is in the chat with the bot." : `${photos} photos are in the chat with the bot.`);
  }
});

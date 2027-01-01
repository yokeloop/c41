// Loading: files go two at a time in pieces of 2 MB. When the connection drops, a file goes on
// from the piece the server has. Until it is there it also lies on the device, so loading goes on
// after c41 was closed.
import { call, pause, Refusal, type Photo } from "./api";
import { all, drop, put, safe } from "./store";

const PIECE = 2 << 20;
export interface Item { key: string; name: string; size: number; sent: number; state: "wait" | "go" | "done" | "bad" | "skip"; error: string; photo: Photo | null }
interface Job { roll: string; file: File; item: Item; looked: Promise<void> }
/** What c41 cannot read stays on the phone and costs no traffic: it takes JPEG and the DNG of a phone. */
async function look(file: File, item: Item): Promise<void> {
  const [a, b, c, d] = new Uint8Array(await file.slice(0, 4).arrayBuffer().catch(() => new ArrayBuffer(0)));
  // a file that cannot be read says so when it is sent
  const jpeg = a === 0xff && b === 0xd8 && c === 0xff;
  const dng = /\.dng$/i.test(file.name) && ((a === 0x49 && b === 0x49 && c === 42 && d === 0) || (a === 0x4d && b === 0x4d && c === 0 && d === 42));
  if (a !== undefined && !jpeg && !dng) item.state = "skip";
}

export const loading = $state<{ items: Record<string, Item[]>; offline: boolean }>({ items: {}, offline: false });
const queue: Job[] = [];
let busy = 0;
let landed: (roll: string, p: Photo) => void = () => {};
export const onLanded = (f: typeof landed) => (landed = f);

export function load(roll: string, files: Iterable<File>, kept = false): void {
  loading.items[roll] ??= [];
  const list = loading.items[roll]; // read back: what was just assigned is not watched, this is
  for (const file of files) {
    const key = `${file.name}|${file.size}|${file.lastModified}`;
    if (list.some((i) => i.key === key && i.state !== "bad")) continue;
    const old = list.findIndex((i) => i.key === key);
    if (old >= 0) list.splice(old, 1);
    list.push({ key, name: file.name, size: file.size, sent: 0, state: "wait", error: "", photo: null });
    const item = list[list.length - 1];
    queue.push({ roll, file, item, looked: look(file, item) });
    if (!kept) put("files", () => (item.state === "wait" || item.state === "go" ? { id: `${roll}|${key}`, roll, file } : null));
  }
  next();
}
/** What was on its way when c41 was closed. */
export async function resume(): Promise<void> {
  for (const f of await all<{ roll: string; file: File }>("files")) load(f.roll, [f.file], true);
}
/** Forget what has landed and what was refused, once everything is over. */
export const clear = (roll: string) => delete loading.items[roll];
const going = (i: Item) => i.state === "wait" || i.state === "go";
/** Whether this roll, or any, is loading. */
export const active = (roll?: string) => (roll ? (loading.items[roll] ?? []) : Object.values(loading.items).flat()).some(going);
const anything = () => busy > 0 || queue.length > 0;
addEventListener("beforeunload", (e) => anything() && !safe() && e.preventDefault());

// the screen stays on while photos load: a phone that falls asleep stops them
let light: WakeLockSentinel | null = null;
async function shine() {
  if (!anything()) return void (light?.release(), (light = null));
  if (document.hidden || (light && !light.released)) return;
  light = await navigator.wakeLock?.request("screen").catch(() => null) ?? null;
}
document.addEventListener("visibilitychange", shine);

function next(): void {
  while (busy < 2 && queue.length) {
    busy++;
    const job = queue.shift()!;
    send(job).finally(() => (busy--, drop("files", `${job.roll}|${job.item.key}`), next()));
  }
  shine();
}

async function send({ roll, file, item, looked }: Job): Promise<void> {
  await looked;
  if (item.state === "skip") return;
  item.state = "go";
  let wait = 1000;
  for (;;) {
    try {
      let a = await call<{ id?: string; received?: number; photo?: Photo }>("POST", `/api/rolls/${roll}/uploads`, { key: item.key, name: file.name, size: file.size });
      const id = a.id;
      while (!a.photo) {
        const at = a.received ?? 0;
        item.sent = at;
        a = await call("PUT", `/api/uploads/${id}?at=${at}`, file.slice(at, at + PIECE));
        loading.offline = false;
        wait = 1000;
      }
      item.sent = file.size;
      item.photo = a.photo;
      item.state = "done";
      landed(roll, a.photo);
      return;
    } catch (e) {
      const r = e instanceof Refusal ? e : new Refusal(-1, "This file can no longer be read. Choose it again.");
      // no connection or a server that is being renewed: wait and go on; a clear refusal ends it
      if (r.status === 0 || r.status >= 500 && r.status !== 507) {
        loading.offline = r.status === 0;
        await pause(wait);
        wait = Math.min(wait * 2, 15000);
        continue;
      }
      item.state = "bad";
      item.error = r.message;
      return;
    }
  }
}

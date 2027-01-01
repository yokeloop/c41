// Loading: files go two at a time in pieces of 2 MB. When the connection drops, a file goes on
// from the piece the server has; the same file chosen again after a reload does too.
import { call, Refusal, type Photo } from "./api";

const PIECE = 2 << 20;
export interface Item { key: string; name: string; size: number; sent: number; state: "wait" | "go" | "done" | "bad"; error: string; photo: Photo | null }
interface Job { roll: string; file: File; item: Item }

export const loading = $state<{ items: Record<string, Item[]>; offline: boolean }>({ items: {}, offline: false });
const queue: Job[] = [];
let busy = 0;
let landed: (roll: string, p: Photo) => void = () => {};
export const onLanded = (f: typeof landed) => (landed = f);

const pause = (ms: number) => new Promise<void>((ok) => {
  const end = () => (clearTimeout(t), removeEventListener("online", end), ok());
  const t = setTimeout(end, ms);
  addEventListener("online", end);
});

export function load(roll: string, files: Iterable<File>): void {
  loading.items[roll] ??= [];
  const list = loading.items[roll]; // read back: what was just assigned is not watched, this is
  for (const file of files) {
    const key = `${file.name}|${file.size}|${file.lastModified}`;
    if (list.some((i) => i.key === key && i.state !== "bad")) continue;
    const old = list.findIndex((i) => i.key === key);
    if (old >= 0) list.splice(old, 1);
    list.push({ key, name: file.name, size: file.size, sent: 0, state: "wait", error: "", photo: null });
    queue.push({ roll, file, item: list[list.length - 1] });
  }
  next();
}
/** Forget what has landed and what was refused, once everything is over. */
export const clear = (roll: string) => delete loading.items[roll];
export const active = (roll: string) => (loading.items[roll] ?? []).some((i) => i.state === "wait" || i.state === "go");
const anything = () => busy > 0 || queue.length > 0;
addEventListener("beforeunload", (e) => anything() && e.preventDefault());

function next(): void {
  while (busy < 2 && queue.length) {
    busy++;
    send(queue.shift()!).finally(() => (busy--, next()));
  }
}

async function send({ roll, file, item }: Job): Promise<void> {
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

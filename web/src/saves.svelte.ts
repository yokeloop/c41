// Edits, and what is left out, go to the server one after another for each photo. They lie on the
// device until they are there, so without a connection one can edit on, close c41 and come back.
import { call, pause, Refusal, wait } from "./api";
import type { Edit } from "./ed/edit";
import type { Frame } from "./ed/types";
import { all, drop, put, safe } from "./store";

interface Job { method: string; path: string; body: object }
/** A photo as it was left here, and what the server has not heard yet. */
interface Left { id: string; edit: Edit | null; keep: boolean; since: string | null; own: boolean; rev: number; line: Job[] }
const left = new Map<string, Left & { heard: number; running: boolean }>();
const frames = new Map<string, Frame>();
export const saves = $state({ waiting: 0, error: "" });
addEventListener("beforeunload", (e) => saves.waiting > 0 && !safe() && e.preventDefault());

const plain = <T>(x: T): T => JSON.parse(JSON.stringify(x));
function store(id: string): void {
  put("edits", () => {
    const l = left.get(id);
    return l ? plain({ id, edit: l.edit, keep: l.keep, since: l.since, own: l.own, rev: l.rev, line: l.line }) : null;
  });
}
function add(frame: Frame, job: Job): void {
  frames.set(frame.id, frame);
  const was = left.get(frame.id);
  const l = { ...(was ?? { id: frame.id, line: [] as Job[], heard: 0, running: false }), edit: plain(frame.edit), keep: frame.keep, since: frame.since, own: frame.own, rev: frame.rev };
  l.line.push(plain(job));
  left.set(frame.id, l);
  saves.waiting++;
  store(frame.id);
  if (!l.running) run(frame.id);
}
export const save = (frame: Frame, edit: Edit, label: string) => add(frame, { method: "PUT", path: `/api/photos/${frame.id}/edit`, body: { edit, label, since: frame.since } });
export const keep = (frame: Frame) => add(frame, { method: "PATCH", path: `/api/photos/${frame.id}`, body: { keep: frame.keep } });

async function run(id: string): Promise<void> {
  const now = () => left.get(id)!;
  now().running = true;
  for (let ms = 1000; now().line.length; ) {
    const j = now().line[0];
    try {
      const a = await call<{ rev?: number }>(j.method, j.path, j.body);
      if (a?.rev) {
        now().rev = a.rev;
        const f = frames.get(id);
        // the picture is asked for again when the last edit is there
        if (f && !now().line.slice(1).some((x) => x.method === "PUT")) f.rev = a.rev;
      }
      saves.error = "";
      ms = 1000;
    } catch (e) {
      const r = e as Refusal;
      saves.error = r.status === 0 ? "No connection. Edits are kept on this device and go out when it is back." : r.message;
      if (r.status === 0 || r.status === 401 || r.status >= 500) {
        await pause(ms);
        if (!left.has(id)) return;
        ms = Math.min(ms * 2, 15000);
        continue;
      }
    }
    if (!left.has(id)) return;
    now().line.shift();
    saves.waiting--;
    store(id);
  }
  now().running = false;
  now().heard = performance.now();
}
/** What an earlier window left. */
export async function resume(): Promise<void> {
  for (const l of await all<Left>("edits")) {
    if (left.has(l.id)) continue;
    left.set(l.id, { ...l, heard: 0, running: false });
    saves.waiting += l.line.length;
    if (l.line.length) run(l.id);
  }
}
/** Photos as the server told them at `asked`, or as it did once (`kept`): what was done here since stays. */
export function over(list: Frame[], kept: boolean, asked: number): void {
  for (const f of list) {
    frames.set(f.id, f);
    const l = left.get(f.id);
    if (!l) continue;
    if (kept || l.line.length || l.heard > asked) {
      f.edit = plain(l.edit);
      f.keep = l.keep;
      f.since = l.since;
      f.own = l.own ?? f.own;
      f.rev = Math.max(f.rev, l.rev);
    } else {
      left.delete(f.id);
      drop("edits", f.id);
    }
  }
}
export function forget(): void {
  left.clear();
  frames.clear();
  saves.waiting = 0;
  saves.error = "";
}
/** When everything is saved. */
export async function settled(): Promise<void> {
  while (saves.waiting) await wait(100);
}

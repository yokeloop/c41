// Edits go to the server one after another for each photo; while one is on its way only the newest
// next one waits. Without a connection they wait for it.
import { call, Refusal, wait } from "./api";
import type { Edit } from "./ed/edit";
import type { Frame } from "./ed/types";

interface Save { edit: Edit; label: string; since: string | null }
const next = new Map<string, Save[]>();
export const saves = $state({ waiting: 0, error: "" });
addEventListener("beforeunload", (e) => saves.waiting > 0 && e.preventDefault());

export function save(frame: Frame, edit: Edit, label: string): void {
  const s = { edit, label, since: frame.since };
  saves.waiting++;
  const line = next.get(frame.id);
  if (line) return void line.push(s);
  next.set(frame.id, [s]);
  run(frame);
}
async function run(frame: Frame): Promise<void> {
  const line = next.get(frame.id)!;
  for (let pause = 1000; line.length; ) {
    try {
      const { rev } = await call<{ rev: number }>("PUT", `/api/photos/${frame.id}/edit`, line[0]);
      if (line.length === 1) frame.rev = rev;
      saves.error = "";
      pause = 1000;
    } catch (e) {
      const r = e as Refusal;
      saves.error = r.status === 0 ? "No connection. Edits are kept here and go out when it is back." : r.message;
      if (r.status === 0 || r.status >= 500) {
        await wait(pause);
        pause = Math.min(pause * 2, 15000);
        continue;
      }
    }
    line.shift();
    saves.waiting--;
  }
  next.delete(frame.id);
}
/** When everything is saved. */
export async function settled(): Promise<void> {
  while (saves.waiting) await wait(100);
}

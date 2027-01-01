import type { Edit } from "./ed/edit";
import type { Frame } from "./ed/types";

// Some of Telegram's windows keep no cookies: then the page holds the key of the visit itself, for
// as long as it is open, and the addresses of pictures carry a second key that opens only them.
let key = "", view = "";
export const bare = (k: string, v: string) => ((key = k), (view = v));
export const pic = (path: string) => (view ? `${path}${path.includes("?") ? "&" : "?"}k=${view}` : path);

export class Refusal extends Error {
  constructor(public status: number, message: string) { super(message); }
}
/** A call to the server; a refusal carries the server's own words. */
export const call = async <T = void>(method: string, path: string, body?: unknown): Promise<T> => (await ask<T>(method, path, body)).data;
/** The same; `kept` says that the server was out of reach and this is its last answer, kept on the device. */
export async function ask<T>(method: string, path: string, body?: unknown): Promise<{ data: T; kept: boolean }> {
  const raw = body instanceof Blob;
  let r: Response;
  try {
    r = await fetch(path, { method, body: raw ? body : body === undefined ? undefined : JSON.stringify(body), headers: { ...(key && { authorization: `Bearer ${key}` }), ...(body !== undefined && !raw && { "content-type": "application/json" }) } });
  } catch {
    throw new Refusal(0, "No connection to c41.");
  }
  const text = await r.text();
  let data: any = {};
  try { data = text ? JSON.parse(text) : {}; } catch {}
  if (!r.ok && r.status !== 409) throw new Refusal(r.status, data.error ?? "Something broke on our side. Try again.");
  return { data, kept: r.headers.has("x-c41-kept") };
}

export interface Photo { id: string; name: string; width: number; height: number; keep: boolean; size: number; edit: Edit | null; rev: number; since: string | null; own: boolean }
export interface Roll { id: string; name: string; look: Edit | null; lookSince: string | null; photos: Frame[]; version: number; going: number | null; changed: string[]; versions: { n: number; at: number }[] }
export interface RollLine { id: string; name: string; at: number; photos: number; first: { id: string; rev: number }[]; version: number; going: number | null; changed: number }
export interface Print { id: string; photo: string; name: string; state: "wait" | "done" | "bad"; width: number; height: number; size: number }
export interface Version { n: number; done: boolean; at: number | null; prints: Print[] }

export const frameOf = (p: Photo): Frame => ({ id: p.id, name: p.name, w: p.width, h: p.height, keep: p.keep, edit: p.edit, rev: p.rev, since: p.since, own: p.own });
/** A copy of a photo; with the number of its edit, the photo as the edit leaves it. */
export const src = (id: string, size: "s" | "m", rev = 0) => pic(rev ? `/api/photos/${id}/now/${size}?r=${rev}` : `/api/photos/${id}/${size}`);
export const count = (n: number, one: string) => `${n} ${one}${n === 1 ? "" : "s"}`;
export const day = (at: number) => { const d = new Date(at * 1000); return d.toLocaleDateString("en-GB", { day: "numeric", month: "long", year: d.getFullYear() === new Date().getFullYear() ? undefined : "numeric" }); };
export const megabytes = (n: number) => (n >= 1e9 ? `${(n / 1e9).toFixed(1)} GB` : `${Math.max(1, Math.round(n / 1e6))} MB`);
/** Waits, but not longer than until the connection is back. */
export const pause = (ms: number) => new Promise<void>((ok) => {
  const end = () => (clearTimeout(t), removeEventListener("online", end), ok());
  const t = setTimeout(end, ms);
  addEventListener("online", end);
});
export const wait = (ms: number) => new Promise<void>((ok) => setTimeout(ok, ms));

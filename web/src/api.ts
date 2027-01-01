export class Refusal extends Error {
  constructor(public status: number, message: string) { super(message); }
}
/** A call to the server; a refusal carries the server's own words. */
export async function call<T = void>(method: string, path: string, body?: unknown): Promise<T> {
  const raw = body instanceof Blob;
  let r: Response;
  try {
    r = await fetch(path, { method, body: raw ? body : body === undefined ? undefined : JSON.stringify(body), headers: body === undefined || raw ? {} : { "content-type": "application/json" } });
  } catch {
    throw new Refusal(0, "No connection to c41.");
  }
  const text = await r.text();
  let data: any = {};
  try { data = text ? JSON.parse(text) : {}; } catch {}
  if (!r.ok && r.status !== 409) throw new Refusal(r.status, data.error ?? "Something broke on our side. Try again.");
  return data as T;
}
export interface Photo { id: string; name: string; width: number; height: number; keep: boolean; size: number }
export interface Roll { id: string; name: string; photos: Photo[] }
export interface RollLine { id: string; name: string; at: number; photos: number; first: string[] }
export const src = (id: string, size: "s" | "m") => `/api/photos/${id}/${size}`;
export const count = (n: number, one: string) => `${n} ${one}${n === 1 ? "" : "s"}`;

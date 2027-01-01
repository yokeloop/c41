// What must outlive the page lies in the browser's own database until the server has it: files on
// their way ("files") and edits ("edits"), each under the person they belong to.
type Name = "files" | "edits";
let me = "";
let broken = false, writing = 0;
let line: Promise<unknown> = Promise.resolve();
let db: Promise<IDBDatabase> | null = null;

const done = <T>(r: IDBRequest<T>) => new Promise<T>((ok, no) => ((r.onsuccess = () => ok(r.result)), (r.onerror = () => no(r.error))));
function open(): Promise<IDBDatabase> {
  db ??= new Promise((ok, no) => {
    const r = indexedDB.open("c41", 1);
    r.onupgradeneeded = () => { for (const n of ["files", "edits"]) r.result.createObjectStore(n, { keyPath: "id" }); };
    r.onsuccess = () => ok(r.result);
    r.onerror = () => no(r.error);
  });
  return db;
}
/** Writes go one after another; the page works on when the browser refuses them. */
function write(name: Name, act: (s: IDBObjectStore) => void): void {
  writing++;
  line = line.then(async () => {
    const t = (await open()).transaction(name, "readwrite");
    act(t.objectStore(name));
    await new Promise<void>((ok, no) => ((t.oncomplete = () => ok()), (t.onabort = t.onerror = () => no(t.error))));
  }).catch(() => void (broken = true)).finally(() => writing--);
}
export const whose = (id: string) => void (me = id);
/** `of` is asked when its turn comes: null means there is nothing to keep any more. */
export const put = (name: Name, of: () => { id: string } | null) => write(name, (s) => { const v = of(); if (v) s.put({ ...v, me }); });
export const drop = (name: Name, id: string) => write(name, (s) => s.delete(id));
export async function all<T>(name: Name): Promise<T[]> {
  try { return ((await done((await open()).transaction(name).objectStore(name).getAll())) as (T & { me: string })[]).filter((x) => x.me === me); } catch { return []; }
}
/** Everything handed over so far lies on the device. */
export const safe = () => !broken && !writing;
export const written = () => line.then(() => !broken);

/** One window takes up what an earlier one left; a second one next to it does not. */
let first: Promise<boolean> | null = null;
export const firstWindow = () => (first ??= new Promise((ok) => {
  if (!navigator.locks) return ok(true);
  navigator.locks.request("c41", { ifAvailable: true }, (l) => (ok(!!l), l ? new Promise(() => {}) : undefined)).catch(() => ok(true));
}));

/** Pictures and answers kept by sw.js. */
export const forgetPictures = () => Promise.all(["small", "large", "answers"].map((n) => globalThis.caches?.delete(n))).catch(() => {});
/** Signing out leaves nothing of the person here. */
export async function forgetAll(): Promise<void> {
  for (const n of ["files", "edits"] as const) write(n, (s) => s.clear());
  await Promise.all([line, forgetPictures(), globalThis.caches?.delete("shared")]).catch(() => {});
}

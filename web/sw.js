// What makes c41 an app: the page, the films and the copies of photos that were seen lie on the
// device, so it opens at once and works without a connection; and the phone's gallery can share into it.
// vite.config.ts fills in the three values. Inside Telegram it does not run.
const VERSION = "%VERSION%", FILMS = "%FILMS%", FILES = ["%FILES%"];
const SHELL = `shell-${VERSION}`, TABLES = `films-${FILMS}`, SMALL = "small", LARGE = "large", ANSWERS = "answers", SHARED = "shared";
const ROOM = { [SMALL]: 4000, [LARGE]: 600, [ANSWERS]: 600 };

addEventListener("install", (e) => {
  skipWaiting();
  e.waitUntil(caches.open(SHELL).then((c) => c.addAll(FILES.map((f) => new Request(f, { cache: "reload" })))));
});
addEventListener("activate", (e) => e.waitUntil(clients.claim()));
// What an older version left is cleared away on the side: screens wait for a worker that is becoming active.
let tidied;
const tidy = () => (tidied ??= caches.keys().then((all) => Promise.all(all.filter((k) => ![SHELL, TABLES, SMALL, LARGE, ANSWERS, SHARED].includes(k)).map((k) => caches.delete(k)))).catch(() => {}));

addEventListener("fetch", (e) => {
  const q = e.request, url = new URL(q.url), p = url.pathname;
  if (url.origin !== location.origin) return;
  if (registration.active?.state === "activated") e.waitUntil(tidy());
  if (q.method === "POST" && p === "/share") return e.respondWith(shared(q));
  if (q.method !== "GET") return;
  if (/^\/api\/(photos|prints)\/[^/]+\/(now\/)?[sm]$/.test(p)) return e.respondWith(picture(e, url));
  if (/^\/api\/(me|account|looks|rolls(\/[^/]+(\/versions\/\d+)?)?|photos\/[^/]+\/steps)$/.test(p)) return e.respondWith(answer(e, p));
  if (/^\/(api|d|bot|healthz)(\/|$)/.test(p)) return;
  if (p.startsWith("/films/")) return e.respondWith(first(e, TABLES, p));
  if (q.mode === "navigate") return e.respondWith(caches.match("/", { cacheName: SHELL }).then((r) => r ?? fetch(q)));
  if (p.startsWith("/assets/") || FILES.includes(p)) return e.respondWith(first(e, SHELL, p));
});

/** From the device, or from the server and then kept. */
async function first(e, name, key) {
  const c = await caches.open(name), had = await c.match(key);
  if (had) return had;
  const r = await fetch(e.request);
  // an address that is not there is answered with the page: that is not kept
  if (r.ok && !r.headers.get("content-type")?.startsWith("text/html")) e.waitUntil(keep(c, name, key, r.clone()));
  return r;
}
let puts = 0;
async function keep(c, name, key, r) {
  try {
    await c.put(key, r);
    if (ROOM[name] && ++puts % 50 === 0) for (const k of (await c.keys()).slice(0, -ROOM[name])) await c.delete(k);
  } catch {} // no room on the device: it goes on without
}

/** A picture at one address never changes; of an edited one only the newest is kept. */
async function picture(e, url) {
  const p = url.pathname, name = p.endsWith("m") ? LARGE : SMALL, c = await caches.open(name);
  const key = p + (url.searchParams.has("r") ? `?r=${url.searchParams.get("r")}` : "");
  const had = await c.match(key);
  if (had) return had;
  try {
    const r = await fetch(e.request);
    if (r.ok) {
      const copy = r.clone();
      e.waitUntil(c.delete(p, { ignoreSearch: true }).then(() => keep(c, name, key, copy)));
    }
    return r;
  } catch (x) {
    // no connection: the edit before it, or the photo without one
    const near = await c.match(p, { ignoreSearch: true }) ?? await c.match(p.replace("/now/", "/"));
    if (near) return near;
    throw x;
  }
}

/** The server's word first; what it said last time when it cannot be reached, marked so. */
async function answer(e, p) {
  const c = await caches.open(ANSWERS);
  const old = async () => {
    const r = await c.match(p);
    if (!r) return null;
    const h = new Headers(r.headers);
    h.set("x-c41-kept", "1");
    return new Response(r.body, { headers: h });
  };
  const fresh = fetch(e.request).then((r) => {
    if (r.ok) e.waitUntil(keep(c, ANSWERS, p, r.clone()));
    else if (r.status === 404) e.waitUntil(c.delete(p));
    return r;
  });
  e.waitUntil(fresh.catch(() => {}));
  try {
    // who is here does not hold the start up on a poor connection
    const r = p === "/api/me" ? await Promise.race([fresh, new Promise((ok) => setTimeout(ok, 2500)).then(old).then((r) => r ?? fresh)]) : await fresh;
    return r.status >= 502 && r.status <= 504 ? (await old()) ?? r : r;
  } catch (x) {
    const r = await old();
    if (r) return r;
    throw x;
  }
}

/** Photos from the gallery's Share: put down here, the page asks which roll they go into. */
async function shared(q) {
  try {
    const files = (await q.formData()).getAll("photos").filter((f) => typeof f !== "string" && f.size);
    await caches.delete(SHARED);
    const c = await caches.open(SHARED);
    for (const [i, f] of files.entries()) await c.put(`/shared/${String(i).padStart(4, "0")}`, new Response(f, { headers: { "content-type": f.type || "image/jpeg", "x-name": encodeURIComponent(f.name), "x-at": String(f.lastModified) } }));
  } catch {}
  return Response.redirect("/share", 303);
}

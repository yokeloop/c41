// The films: tables of 32 points a side, laid out as slices (public/films, each folder with its licence).
import type { Lut } from "./gl/engine";
export interface LookInfo { key: string; name: string; group: string; file: string; size: number; note?: string }

let index: Promise<LookInfo[]> | null = null;
export function looks(): Promise<LookInfo[]> {
  index ??= fetch("/films/index.json").then((r) => { if (!r.ok) throw new Error(); return r.json(); }).catch(() => ((index = null), []));
  return index!;
}
const cache = new Map<string, Promise<Lut | null>>();
export function loadLut(key: string): Promise<Lut | null> {
  const had = cache.get(key);
  if (had) return had;
  const p = looks().then(async (all) => {
    const l = all.find((x) => x.key === key);
    if (!l) return null;
    const img = new Image();
    img.src = `/films/${l.file}`;
    await img.decode();
    return { size: l.size, image: img };
  });
  cache.set(key, p);
  // a table that did not come is asked for again
  p.then((l) => !l && cache.delete(key), () => cache.delete(key));
  return p;
}

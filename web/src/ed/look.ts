import type { Edit, Frame } from "./types";
/** Proportion (width / height) of what an edit leaves. */
export function aspect(f: Pick<Frame, "w" | "h">, e: Edit | null): number {
  const [W, H] = (e?.turn ?? 0) % 2 ? [f.h, f.w] : [f.w, f.h];
  const c = e?.crop ?? { l: 0, t: 0, r: 1, b: 1 };
  return (W * (c.r - c.l)) / (H * (c.b - c.t));
}

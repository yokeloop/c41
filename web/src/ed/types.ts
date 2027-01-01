import type { Edit } from "./edit";
export { NO_EDIT, type Edit } from "./edit";
/** A photo as the editor sees it. */
export interface Frame {
  id: string;
  name: string;
  w: number;
  h: number;
  keep: boolean;
  edit: Edit | null;
  /** grows with every saved edit */
  rev: number;
  /** when it first wore these settings */
  since: string | null;
  /** its settings were made for it; otherwise it wears the look of the roll */
  own: boolean;
}
export interface Step { n: number; label: string; at: string; edit: Edit }

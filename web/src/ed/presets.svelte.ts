// Presets: whole recipes (film and sliders) in one tap. A preset leaves the geometry and the exposure alone.
import { normalize, NO_EDIT, type Edit } from "./edit";
import { LIBRARY } from "./library";
export interface Preset { name: string; group: string; note?: string; edit: Partial<Edit> }
export const PRESETS: Preset[] = LIBRARY;
export const withPreset = (e: Edit, p: Preset): Edit => ({ ...normalize({ ...NO_EDIT, exposure: e.exposure, ...p.edit }), turn: e.turn, angle: e.angle, crop: e.crop });

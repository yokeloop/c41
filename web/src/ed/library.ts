// The presets: a film table with tone, colour and finish around it. Exposure is left out on purpose:
// the frame keeps its own, so presets can be tried one after another.
import type { Curves, Edit } from "./edit";
import type { Preset } from "./presets.svelte";

const film = (name: string, amount = 100): Edit["look"] => ({ key: `film:${name}`, amount });

/** Blacks lifted by `b`, whites held back by `w`: the faded print. */
const fade = (b: number, w = 0.03): Curves => ({ m: [[0, b], [0.25, 0.25 + b * 0.3], [0.75, 0.75 - w * 0.2], [1, 1 - w]] });
/** An S through the middle by `k`. */
const punch = (k: number): Curves => ({ m: [[0, 0], [0.25, 0.25 - k], [0.75, 0.75 + k], [1, 1]] });

type Row = [name: string, note: string, edit: Partial<Edit>];
const group = (g: string, rows: Row[]): Preset[] => rows.map(([name, note, edit]) => ({ name, note, group: g, edit: { scale: 3, ...edit } }));

export const LIBRARY: Preset[] = [
  ...group("Street", [
    ["Bangkok Noon", "hard sun, deep sky", { look: film("brick"), contrast: 18, highlights: -22, vibrance: 12, clarity: 10, grain: 14 }],
    ["Old Town", "warm skin, soft shadows", { look: film("linen"), temp: 250, highlights: -20, shadows: 18, vibrance: 8, grain: 20 }],
    ["Taxi", "loud reds and yellows", { look: film("signal"), contrast: 12, vibrance: 18, blacks: -10, grain: 10 }],
    ["Concrete", "colour held back, hard midtones", { look: film("nickel", 80), contrast: 20, clarity: 22, saturation: -12, grain: 24 }],
    ["Corner Shop", "green shade, everyday", { look: film("kiosk"), tint: -6, shadows: 12, contrast: 8, grain: 26 }],
    ["After Rain", "cool negative, open shadows", { look: film("mint"), temp: -350, shadows: 22, highlights: -12, dehaze: 8, grain: 16 }],
    ["Dust", "dry and yellow", { look: film("market", 80), temp: 400, saturation: -10, curve: fade(0.05), grain: 28 }],
  ]),
  ...group("Night", [
    ["Night Market", "cool tungsten film, red glow around the lamps", { look: film("dusk"), temp: -700, tint: -8, shadows: 14, highlights: -18, vibrance: 10, halation: 60, grain: 28 }],
    ["Night Market Burnt", "two stops over, black and burning", { look: film("dusk-deep"), temp: -550, tint: -6, contrast: 14, blacks: -18, vibrance: 14, halation: 90, grain: 44 }],
    ["Night Market Warm", "lamps left yellow, a soft halo", { look: film("dusk"), temp: 250, shadows: 10, highlights: -22, clarity: -8, halation: 50, grain: 26 }],
    ["Neon", "deep black, colour only in the light", { look: film("dusk-deep"), blacks: -22, vibrance: 22, highlights: -18, dehaze: 6, grain: 26 }],
    ["Tungsten", "cool shadows, warm lamps", { look: film("arcade"), temp: -450, tint: -6, shadows: 14, highlights: -20, grain: 34 }],
    ["Night Bus", "green tubes, tired light", { look: film("tension", 70), contrast: 10, shadows: 10, grain: 32 }],
    ["Blue Hour", "blue over everything but the windows", { look: film("crisp-winter", 55), temp: -500, highlights: -14, blacks: -8, grain: 14 }],
    ["Last Train", "teal shadows, amber lamps", { look: film("teal-and-amber", 65), highlights: -15, blacks: -8, vignette: -14, grain: 22 }],
    ["Bar Light", "amber and brown, close", { look: film("porch", 70), temp: 350, contrast: 10, vignette: -20, grain: 28 }],
    ["Ultramarine", "night made of one colour", { look: film("fog-night", 100), temp: -350, contrast: 30, highlights: 12, grain: 20 }],
  ]),
  ...group("Faded", [
    ["Family Album", "1970s print, warm and pale", { look: film("lagoon"), temp: 450, saturation: -14, curve: fade(0.09, 0.05), grain: 24 }],
    ["Postcard", "a print left in the window", { look: film("brick-pale"), saturation: -8, curve: fade(0.07, 0.04), vibrance: 10, grain: 16 }],
    ["Milk", "low contrast, pale colour", { look: film("linen-soft"), contrast: -18, shadows: 20, saturation: -16, curve: fade(0.08, 0.02), grain: 14 }],
    ["Out of Date", "past its day", { look: film("backyard"), tint: 8, curve: fade(0.05, 0.05), grain: 42 }],
    ["Sun Bleached", "yellow light, lost blues", { look: film("less-blue", 60), temp: 500, contrast: -8, curve: fade(0.06, 0.02), grain: 18 }],
  ]),
  ...group("Cinema", [
    ["Teal Street", "teal and orange, quiet", { look: film("teal-and-amber-soft"), contrast: 8, highlights: -14, grain: 16 }],
    ["Hong Kong 1994", "green shadows, red skin, grain", { look: film("toxic", 55), highlights: -20, vibrance: 14, vignette: -16, grain: 36 }],
    ["Bleak", "grey-green, no comfort", { look: film("bleak-teal", 75), contrast: 14, saturation: -10, clarity: 12, grain: 22 }],
    ["Silver Screen", "bleach bypass, hard", { look: film("nickel-hard", 45), highlights: -25, clarity: 14, saturation: -12, grain: 26 }],
    ["Desert", "amber land, pale sky", { look: film("smoke", 80), temp: 300, contrast: 18, grain: 14 }],
    ["Late Show", "purple shadows, gold light", { look: film("late-sun", 50), highlights: -10, vignette: -14, grain: 18 }],
    ["Dream", "pink air, turquoise shade", { look: film("rose-gold", 70), clarity: -18, highlights: -10, grain: 12 }],
  ]),
  ...group("Instant", [
    ["Yellow Square", "yellow whites, teal blacks", { look: film("canary", 75), clarity: -10, vignette: -16, grain: 12 }],
    ["Cold Pack", "kept in the fridge", { look: film("freezer", 70), contrast: 8, vignette: -12, grain: 14 }],
    ["Shoebox", "brown and warm", { look: film("caramel", 60), contrast: 10, vignette: -18, grain: 18 }],
    ["Peel Apart", "clean and bright", { look: film("clean-pack"), contrast: 6, vibrance: 8, grain: 10 }],
    ["Expired Pack", "orange fog", { look: film("rust-fog", 130), contrast: 16, grain: 24 }],
  ]),
  ...group("Slide", [
    ["Magazine 1985", "dense, cool blue", { look: film("cobalt"), contrast: 10, highlights: -18, vibrance: 10, grain: 10 }],
    ["Rainforest", "deep wet greens", { look: film("monsoon"), shadows: 16, vibrance: 10, grain: 6 }],
    ["Cross Process", "slide in the wrong bath", { look: film("tunnel"), contrast: 16, vibrance: 14, vignette: -26, grain: 28 }],
    ["Redscale", "film loaded back to front", { look: film("rust"), temp: 600, contrast: 12, grain: 26 }],
  ]),
  ...group("B&W", [
    ["Gravel Street", "grit and deep black", { look: film("gravel"), contrast: 22, blacks: -14, clarity: 16, grain: 44 }],
    ["Gravel at Midnight", "pushed until it breaks", { look: film("gravel-hard"), highlights: -14, clarity: 20, grain: 62 }],
    ["Tokyo Dark", "black first, light last", { look: film("ink"), contrast: 34, blacks: -28, clarity: 24, vignette: -18, grain: 56 }],
    ["Long Grey", "long middle, no drama", { look: film("ash"), shadows: 18, highlights: -14, grain: 34 }],
    ["Red Filter", "black skies", { look: film("red-sky"), contrast: 10, shadows: 16, grain: 20 }],
    ["Infrared", "white leaves, night at noon", { look: film("white-leaves", 80), shadows: 45, grain: 30 }],
    ["Newsprint", "flat, grey, soft", { look: film("newsprint"), curve: fade(0.08, 0.06), grain: 52 }],
    ["Warm Print", "chocolate blacks", { look: film("cocoa", 85), curve: punch(0.04), grain: 26 }],
    ["Selenium", "cold blacks", { look: film("selenium", 70), curve: punch(0.05), grain: 20 }],
  ]),
  ...group("Quiet", [
    ["Chrome Quiet", "muted, held back", { look: film("slate-road"), highlights: -20, shadows: 14, saturation: -8, grain: 18 }],
    ["Chrome Hard", "muted and hard", { look: film("slate-road", 150), contrast: 26, blacks: -8, grain: 22 }],
    ["Negative Dusk", "cool shadows", { look: film("corner-store"), temp: -300, tint: 6, highlights: -16, grain: 24 }],
    ["Nostalgia", "amber light", { look: film("amber-hour"), temp: 300, curve: fade(0.05), grain: 26 }],
    ["Matte", "soft cinema, lifted black", { look: film("matinee"), contrast: 8, curve: fade(0.06), grain: 16 }],
  ]),
];

<script lang="ts">
  // The photo's one screen: the edit drawn in WebGL over its copy, the decision and the way to the
  // next photo, all in one place. Phone: the picture, one tool at a time over the tabs; the crop is a
  // mode of its own. Desktop: presets and history on the left, histogram and tools on the right.
  // Every finished gesture is a step of the history and is saved at once.
  import { flushSync, onMount, untrack } from "svelte";
  import { cubicOut } from "svelte/easing";
  import { fly } from "svelte/transition";
  import { motion } from "./motion";
  import { EASE, fitted, flight, over, type Rect } from "./moves";
  import { unpacked } from "./unpack";
  import Peek from "./Peek.svelte";
  import { aspect } from "./look";
  import { CALIB, CALIB_NAMES, COLOR_NAMES, CONTROLS, describe, families, isScaled, lookName, normalize, NO_EDIT, ownAfter, rescale, settingsOf, show, styleKey, styles, turned, withSettings, type CalibKey, type Color, type Control, type Curves, type Edit, type Tone } from "./edit";
  import { src } from "../api";
  import { back as leaveStep, push } from "../route.svelte";
  import Cropper from "./Cropper.svelte";
  import type { Histogram as H } from "./gl/engine";
  import { ICONS } from "./icons";
  import { looks, type LookInfo } from "./looks";
  import { drawTiles } from "./thumbs";
  import { PRESETS, withPreset, type Preset } from "./presets.svelte";
  import Stage from "./Stage.svelte";
  import type { Frame, Step } from "./types";
  import Button from "./Button.svelte";
  import CurveEditor from "./CurveEditor.svelte";
  import Decide from "./Decide.svelte";
  import Filmstrip from "./Filmstrip.svelte";
  import Gallery, { type Shelf } from "./Gallery.svelte";
  import Histogram from "./Histogram.svelte";
  import HistoryStep from "./HistoryStep.svelte";
  import IconButton from "./IconButton.svelte";
  import RulerSlider from "./RulerSlider.svelte";
  import Segmented from "./Segmented.svelte";
  import Sheet from "./Sheet.svelte";
  import SliderRow from "./SliderRow.svelte";
  import Swatches from "./Swatches.svelte";

  let { frame, list, move, close, decide, save, history, look = null, lookSince = null, dress }: {
    frame: Frame; list: Frame[]; move: (f: Frame) => void; close: () => void; decide: (f: Frame, keep: boolean) => void;
    save: (f: Frame, e: Edit, label: string) => void; history: (id: string) => Promise<Step[]>;
    /** what the photos without settings of their own wear, and giving them another */
    look?: Edit | null; lookSince?: string | null; dress?: (e: Edit, since: string | null) => void;
  } = $props();

  const RATIOS = [["Original", null], ["Free", null], ["4:5", 4 / 5], ["1:1", 1], ["5:4", 5 / 4], ["3:2", 3 / 2], ["2:3", 2 / 3], ["16:9", 16 / 9]] as const;

  /** The largest rectangle of a pixel ratio inside the turned frame, centred. */
  function centred(q: number, turn: number, f = frame): Edit["crop"] {
    const [W, H] = turn % 2 ? [f.h, f.w] : [f.w, f.h];
    const fq = q * (H / W);
    let w = 1, h = w / fq;
    if (h > 1) (h = 1), (w = fq);
    const l = (1 - w) / 2, t = (1 - h) / 2;
    return w >= 0.9995 && h >= 0.9995 ? null : { l: +l.toFixed(4), t: +t.toFixed(4), r: +(l + w).toFixed(4), b: +(t + h).toFixed(4) };
  }
  /** The ratio of the crop when it is one of the buttons: a corner then keeps it. */
  function ratioOf(e: Edit): number | null {
    if (!e.crop) return null;
    const [W, H] = e.turn % 2 ? [frame.h, frame.w] : [frame.w, frame.h];
    const q = ((e.crop.r - e.crop.l) * W) / ((e.crop.b - e.crop.t) * H);
    return RATIOS.find(([, x]) => x && Math.abs(q / x - 1) < 0.006)?.[1] ?? null;
  }
  /** The edit a frame opens with. */
  const first = (f = frame): Edit => normalize($state.snapshot(f.edit) as Edit | null);

  let draft = $state<Edit>(untrack(first));
  let committed: Edit = untrack(() => normalize($state.snapshot(frame.edit) as Edit | null));
  let ratio = $state<number | null>(untrack(() => ratioOf(draft)));
  let touched = $state(false);

  type Tool = "light" | "curve" | "color" | "mixer" | "effects" | "calib" | "filters" | "presets" | "history";
  let wide = $state(innerWidth >= 900);
  let cropping = $state(false);
  // the geometry the crop was opened with, for the cross on the phone
  let kept: Edit | null = null;
  let tool = $state<Tool>("light");
  let hue = $state<Color>("red");
  let before = $state(false);
  let clean = $state(false);
  let strip = $state(false);
  let menu = $state(false);
  let toast = $state("");
  // the phone's panel put away: only the picture, the decisions and the tools
  let folded = $state(false);
  let hist = $state<H | null>(null);
  let error = $state("");
  let shown = $state({ w: 0, h: 0 });
  // what the photographer moves on every frame stands open, the rest is folded
  const PANELS = "grain-panels-3";
  // a window that keeps nothing has no store either
  function panels(): Record<string, boolean> { try { return JSON.parse(localStorage.getItem(PANELS) || "{}"); } catch { return {}; } }
  let open = $state<Record<string, boolean>>({ light: true, color: true, effects: true, curve: false, mixer: false, calib: false, ...panels() });
  let rightTab = $state<"adjust" | "filters" | "presets">("adjust");
  // no room for the left panel: its presets become a tab on the right
  let narrow = $state(innerWidth <= 1180);
  let off = $state<Record<string, boolean>>({});
  let leftTab = $state<"presets" | "history">("presets");
  let allLooks = $state<LookInfo[]>([]);
  let steps = $state<Step[]>([]);
  // this frame's states for undo and redo
  let undo = $state.raw<Edit[]>([]);
  let redo = $state.raw<Edit[]>([]);

  // another frame: its own edit, history and undo; the tool and the panels stay as they are
  let at = untrack(() => frame.id);
  function load() {
    draft = first();
    committed = normalize($state.snapshot(frame.edit) as Edit | null);
    ratio = ratioOf(draft);
    touched = false;
    before = false;
    undo = [];
    redo = [];
    off = {};
    thumbs = {};
    drawn.clear();
    steps = [];
  }
  $effect.pre(() => {
    if (frame.id === at) return;
    at = frame.id;
    untrack(load);
  });
  $effect(() => {
    const id = frame.id;
    history(id).then((h) => id === frame.id && !touched && (steps = h)).catch(() => {});
  });

  const k = $derived(list.findIndex((f) => f.id === frame.id));

  function say(t: string) {
    toast = t;
    setTimeout(() => (toast = ""), 1400);
  }
  function step(d: number) {
    const g = list[k + d];
    if (g) move(g);
    else say(d > 0 ? "Last frame" : "First frame");
  }
  function setDecision(keep: boolean) {
    decide(frame, keep);
    // what is left out goes on to the next photo
    if (!keep) wide ? step(1) : glide(1);
  }

  // the neighbours' pictures load ahead, both what is shown first and what is drawn on
  $effect(() => {
    for (const d of [1, -1, 2]) {
      const g = list[k + d];
      if (!g) continue;
      if (d !== 2) unpacked(g).catch(() => {});
      else new Image().src = src(g.id, "m");
    }
  });

  onMount(() => {
    looks().then((l) => (allLooks = l));
    cover();
    document.body.style.overflow = "hidden";
    const resize = () => ((wide = innerWidth >= 900), (narrow = innerWidth <= 1180));
    const key = (e: KeyboardEvent) => {
      const t = e.target as HTMLInputElement | null;
      const range = t?.tagName === "INPUT" && t.type === "range";
      if (menu || (t?.tagName === "INPUT" && !range) || t?.tagName === "TEXTAREA") return;
      const c = e.key.toLowerCase();
      if (e.ctrlKey || e.metaKey) {
        if (c === "z") (e.preventDefault(), e.shiftKey ? doRedo() : doUndo());
        return;
      }
      if (e.altKey) return;
      if (cropping && (c === "escape" || c === "enter")) (e.preventDefault(), endCrop(c === "enter" || wide));
      else if (cropping && !wide) return;
      else if (c === "escape") clean ? (clean = false) : close();
      else if (c === "\\") before = true;
      else if (c === "arrowright" && !range) step(1);
      else if (c === "arrowleft" && !range) step(-1);
      else if (c === " ") (e.preventDefault(), step(1));
      else if (c === "f") clean = !clean;
      else if (c === "r") cropping ? endCrop(true) : openCrop();
      else if (c === "[" || c === "]") turnNow(c === "]" ? 1 : 3);
      else if (c === "p") setDecision(true);
      else if (c === "x") setDecision(false);
    };
    const keyup = (e: KeyboardEvent) => e.key === "\\" && (before = false);
    // Back on the phone ends the crop, not the frame, and keeps what was done: undo has the rest
    const back = () => {
      if (cropping && !wide) finishCrop(ending);
      ending = true;
    };
    addEventListener("popstate", back);
    addEventListener("resize", resize);
    addEventListener("keydown", key);
    addEventListener("keyup", keyup);
    return () => {
      removeEventListener("popstate", back);
      removeEventListener("resize", resize);
      removeEventListener("keydown", key);
      removeEventListener("keyup", keyup);
      document.body.style.overflow = "";
    };
  });

  // what the picture shows: the draft without the sections switched off
  const view = $derived.by(() => {
    const e = { ...draft } as Edit;
    for (const c of CONTROLS) if (off[c.section]) (e as any)[c.key] = 0;
    if (off.mixer) delete e.mixer;
    if (off.curve) delete e.curve;
    if (off.calib) delete e.calib;
    if (off.filter) e.look = null;
    return e;
  });

  function record(e: Edit, label: string) {
    // a style keeps the place it was given when it was made
    const key = styleKey(e);
    if (key && !tried.some((x) => JSON.stringify(x) === key)) tried = [...tried, settingsOf(e)].slice(-40);
    frame.since = key ? (worn.find((s) => s.key === key)?.since ?? new Date().toISOString()) : null;
    frame.own = ownAfter(frame.own, $state.snapshot(frame.edit) as Edit | null, e, look);
    frame.edit = e;
    touched = true;
    save(frame, e, label);
    steps = [{ n: (steps[0]?.n ?? 0) + 1, label, at: new Date().toISOString(), edit: e }, ...steps];
  }

  /** A finished gesture: one step of the history, sent at once. */
  function commit(label?: string) {
    const e = normalize($state.snapshot(draft) as Edit);
    if (JSON.stringify(e) === JSON.stringify(committed)) return;
    const text = label ?? describe(committed, e);
    undo = [...undo, committed];
    redo = [];
    committed = e;
    record(e, text);
  }
  function restore(e: Edit, label: string) {
    draft = normalize(structuredClone($state.snapshot(e) as Edit));
    commit(label);
  }
  function jump(e: Edit, label: string) {
    draft = structuredClone(e);
    committed = structuredClone(e);
    record(structuredClone(e), label);
  }
  function doUndo() {
    const e = undo.at(-1);
    if (!e) return;
    undo = undo.slice(0, -1);
    redo = [...redo, committed];
    jump(e, "Undo");
  }
  function doRedo() {
    const e = redo.at(-1);
    if (!e) return;
    redo = redo.slice(0, -1);
    undo = [...undo, committed];
    jump(e, "Redo");
  }

  const set = (key: Tone, v: number) => {
    touched = true;
    // the first touch moves an old edit to the newest, stronger scale
    if (isScaled(key) && draft.scale !== 3) draft = rescale($state.snapshot(draft) as Edit);
    (draft as any)[key] = v;
  };
  const setMix = (c: Color, i: number, v: number) => {
    touched = true;
    const x = [...(draft.mixer?.[c] ?? [0, 0, 0])] as [number, number, number];
    x[i] = v;
    draft.mixer = { ...draft.mixer, [c]: x };
  };
  const setCal = (key: CalibKey, v: number) => ((touched = true), (draft.calib = { ...draft.calib, [key]: v }));
  const setCurve = (c: Curves) => ((touched = true), (draft.curve = c));
  const signed = (v: number) => (v > 0 ? "+" : v < 0 ? "−" : "") + Math.abs(Math.round(v));
  const BANDS = [["Hue", "hue"], ["Saturation", "saturation"], ["Luminance", "luminance"]] as const;
  const bandTrack = (c: Color, i: number) => {
    const s = COLOR_NAMES[c][1], ring = Object.values(COLOR_NAMES).map((x) => x[1]), n = ring.indexOf(s);
    return i === 0 ? `linear-gradient(90deg,${ring[(n + 7) % 8]},${s},${ring[(n + 1) % 8]})` : i === 1 ? `linear-gradient(90deg,#8a8a8a,${s})` : `linear-gradient(90deg,#1a1a1a,${s},#f0f0f0)`;
  };

  const control = (key: Tone) => CONTROLS.find((c) => c.key === key)!;
  const showOf = (c: Control) => (v: number) => show(c.key, v);

  function resetAll() {
    draft = { ...NO_EDIT };
    ratio = null;
    commit("Reset");
  }
  function resetSection(s: string) {
    for (const c of CONTROLS) if (c.section === s) (draft as any)[c.key] = 0;
    if (s === "mixer" || s === "curve" || s === "calib") delete draft[s];
    commit(`Reset ${PANEL[s]}`);
  }

  function pickLook(l: LookInfo | null) {
    draft.look = l ? { key: l.key, amount: draft.look?.key === l.key ? draft.look.amount : 100 } : null;
    commit(l ? `Filter ${l.name}` : "Filter off");
  }
  function applyPreset(p: Preset) {
    draft = withPreset(draft, p);
    commit(`Preset ${p.name}`);
  }
  function wearStyle(e: Edit, from: string) {
    draft = withSettings(draft, $state.snapshot(e) as Edit);
    commit(`Style of frame ${list.findIndex((f) => f.id === from) + 1}`);
  }
  /** The whole look half a stop darker or lighter. */
  function brighter(d: number) {
    set("exposure", Math.min(5, Math.max(-5, Math.round((draft.exposure + d) * 20) / 20)));
    commit();
  }

  // The tiles show this very frame through each filter, preset and style. Only the group in
  // sight is drawn, again when the frame or what lies under the tile has changed.
  let thumbs = $state<Record<string, string>>({});
  let drawn = new Map<string, string>();
  const plain = () => src(frame.id, "s");
  function tiles(shown: boolean, items: { key: string; edit: Edit }[]) {
    const f = frame, id = frame.id;
    const todo = shown ? items.filter((x) => drawn.get(x.key) !== id + JSON.stringify(x.edit)) : [];
    if (!todo.length) return;
    let alive = true;
    const t = setTimeout(() => {
      drawTiles($state.snapshot(f) as Frame, todo, (key, url) => {
        thumbs[key] = url;
        drawn.set(key, id + JSON.stringify(todo.find((x) => x.key === key)!.edit));
      }, () => alive).catch(() => {});
    }, 250);
    return () => ((alive = false), clearTimeout(t));
  }
  // a slider under the finger does not redraw the tiles: they follow the finished gesture
  let settled = $state.raw<Edit>(untrack(() => normalize($state.snapshot(draft) as Edit)));
  $effect(() => {
    const e = normalize($state.snapshot(draft) as Edit);
    const t = setTimeout(() => (settled = e), 450);
    return () => clearTimeout(t);
  });
  const SHELVES = [...new Set(PRESETS.map((p) => p.group))];
  const MINE = "This roll";
  const filtersShown = $derived(!clean && (wide ? rightTab === "filters" : tool === "filters" && !folded));
  const presetsShown = $derived(!clean && (wide ? (narrow ? rightTab === "presets" : leftTab === "presets") : tool === "presets" && !folded));
  // the groups in sight, only their tiles are drawn
  let seenFilms = $state.raw<string[]>([]), seenPresets = $state.raw<string[]>([]);
  const saw = (was: string[], now: string[]) => (was.join() === now.join() ? was : now);
  const lookKey = $derived(styleKey(look));
  // the roll's own look is among them even when no photo wears it: that is the way back to it
  const worn = $derived.by(() => {
    const s = styles(list.map((f) => ({ id: f.id, flag: f.keep ? 0 : -1, edit: f.edit, since: f.since })));
    return look && lookKey && !s.some((x) => x.key === lookKey) ? [...s, { key: lookKey, edit: settingsOf(look), ids: [], since: lookSince ?? "" }].sort((a, b) => (a.since < b.since ? -1 : 1)) : s;
  });
  let asking = $state(false);
  const followers = $derived(list.filter((f) => !f.own).length);
  let tried = $state.raw<Edit[]>([]);
  const mine = $derived(families(worn, tried));
  const wears = $derived(styleKey($state.snapshot(draft) as Edit));
  $effect(() => {
    const at = { ...settled, look: null };
    return tiles(filtersShown, [{ key: "f:", edit: at }, ...allLooks.filter((l) => seenFilms.includes(l.group) && l.file).map((l) => ({ key: `f:${l.key}`, edit: { ...at, look: { key: l.key, amount: 100 } } }))]);
  });
  $effect(() => tiles(presetsShown && seenPresets.includes(MINE), mine.flatMap((f) => f.variants).map((s) => ({ key: `s:${s.key}`, edit: withSettings(settled, s.edit) }))));
  $effect(() => tiles(presetsShown, PRESETS.filter((p) => seenPresets.includes(p.group)).map((p) => ({ key: `p:${p.name}`, edit: withPreset(settled, p) }))));
  const styleName = (e: Edit) => (e.look ? `${allLooks.find((l) => l.key === e.look!.key)?.name ?? lookName(e.look.key)}${e.look.amount === 100 ? "" : ` ${e.look.amount}`}` : "No filter");
  const styleRest = (e: Edit) => describe(NO_EDIT, { ...e, look: null }).replace("No change", "");

  const groups = $derived([...new Set(allLooks.map((l) => l.group))]);
  const filmShelves = $derived<Shelf[]>(
    groups.map((g, i) => ({
      name: g,
      tiles: [
        ...(i === 0 ? [{ key: "f:", name: "None", src: thumbs["f:"] ?? plain(), on: !draft.look, onclick: () => pickLook(null) }] : []),
        ...allLooks.filter((l) => l.group === g).map((l) => ({ key: l.key, name: l.name, title: l.note, src: l.file ? (thumbs[`f:${l.key}`] ?? plain()) : null, on: draft.look?.key === l.key, onclick: () => pickLook(l) })),
      ],
    })),
  );
  const presetShelves = $derived<Shelf[]>([
    {
      name: MINE,
      empty: "Edit a frame and its settings appear here, ready for the next one.",
      tiles: mine.map((f) => {
        const mineAt = f.variants.findIndex((s) => s.key === wears);
        // not on this frame yet: the variant most frames wear
        const at = mineAt >= 0 ? mineAt : f.variants.reduce((b, s, i) => (s.ids.length > f.variants[b].ids.length ? i : b), 0);
        const s = f.variants[at], wear = (i: number) => wearStyle(f.variants[i].edit, f.variants[i].ids[0] ?? frame.id);
        return {
          key: f.key, name: styleName(s.edit), sub: styleRest(s.edit), title: describe(NO_EDIT, s.edit) + (s.ids.length ? `` : ""), src: thumbs[`s:${s.key}`] ?? plain(),
          on: mineAt >= 0, badge: s.key === lookKey ? "roll" : "", count: f.variants.reduce((n, x) => n + x.ids.length, 0), dots: { n: f.variants.length, at, pick: wear }, onclick: () => wear(at),
        };
      }),
    },
    ...SHELVES.map((g) => ({ name: g, tiles: PRESETS.filter((p) => p.group === g).map((p) => ({ key: p.name, name: p.name, title: p.note ? `${p.name}: ${p.note}` : p.name, src: thumbs[`p:${p.name}`] ?? plain(), onclick: () => applyPreset(p) })) })),
  ]);

  const lookInfo = $derived(allLooks.find((l) => l.key === draft.look?.key));

  const time = (iso: string) => new Date(iso).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });
  const PANEL: Record<string, string> = { filter: "Filter", light: "Light", curve: "Curve", color: "Color", mixer: "Color Mixer", effects: "Effects", calib: "Calibration" };
  const changedIn = (s: string) =>
    s === "filter" ? draft.look !== null : s === "mixer" ? !!normalize(draft).mixer : s === "curve" ? !!normalize(draft).curve : s === "calib" ? !!normalize(draft).calib : CONTROLS.some((c) => c.section === s && !!draft[c.key]);
  // the phone's tools, all in sight; what is used now and then opens from inside its section
  const PHONE_TOOLS: { key: Tool; label: string; icon: string }[] = [
    { key: "presets", label: "Presets", icon: "presets" }, { key: "filters", label: "Filters", icon: "film" },
    { key: "light", label: "Light", icon: "exposure" }, { key: "color", label: "Color", icon: "temp" }, { key: "effects", label: "Effects", icon: "vignette" },
  ];
  const PARENT: Partial<Record<Tool, Tool>> = { curve: "light", mixer: "color", calib: "color", history: "light" };
  const home = $derived(PARENT[tool] ?? tool);
  const TITLE: Record<Tool, string> = { ...(PANEL as any), presets: "Presets", filters: "Filters", history: "History" };
  const touchedIn = (k: Tool) => (k === "presets" ? false : k === "filters" ? changedIn("filter") : changedIn(k) || (k === "light" && changedIn("curve")) || (k === "color" && (changedIn("mixer") || changedIn("calib"))));
  function pickTool(k: Tool) {
    if (home === k && tool === k) morph(() => (folded = !folded));
    else if (folded) (tool = k), morph(() => (folded = false));
    else tool = k;
  }
  function fold(s: string) {
    open[s] = !open[s];
    try { localStorage.setItem(PANELS, JSON.stringify(open)); } catch {}
  }
  let ending = true;
  function openCrop() {
    if (cropping) return;
    kept = $state.snapshot(draft) as Edit;
    ratio = ratioOf(draft);
    before = strip = false;
    morph(() => ((clean = false), (cropping = true)));
    if (!wide) root.querySelector(".cropend .ratio.on")?.scrollIntoView({ inline: "center", block: "nearest" });
    if (!wide) push();
  }
  function finishCrop(keep: boolean) {
    if (!keep && kept) draft = { ...draft, crop: kept.crop, angle: kept.angle, turn: kept.turn };
    morph(() => (cropping = false));
    if (keep) commit();
    kept = null;
  }
  function endCrop(keep: boolean) {
    if (wide) return finishCrop(keep);
    ending = keep;
    leaveStep("");
  }
  /** On the desktop every move of the crop is a step at once; on the phone the tick makes one of them all. */
  const cropped = (label?: string) => wide && commit(label);

  function pickRatio(name: string, q: number | null) {
    ratio = q;
    if (name === "Original") draft.crop = null;
    if (q) draft.crop = centred(q, draft.turn);
    cropped(`Crop ${name}`);
  }
  function turn(d: 1 | 3) {
    draft.turn = (draft.turn + d) % 4;
    if (ratio) draft.crop = centred(ratio, draft.turn);
    else draft.crop = null;
    cropped(d === 1 ? "Rotate right" : "Rotate left");
  }
  /** Without opening the crop: one step at once, and a crop that is there turns along with the photo. */
  function turnNow(d: 1 | 3) {
    if (cropping) return turn(d);
    draft = turned($state.snapshot(draft) as Edit, d);
    commit(d === 1 ? "Rotate right" : "Rotate left");
  }

  // --- the picture under the hand and its moves; transforms only, straight on the element ---
  let track = $state<HTMLElement>();
  // the ready copy of this frame lies over the stage until the stage has developed it
  let covering = $state(true);
  let coverTimer: ReturnType<typeof setTimeout> | undefined;
  function cover() {
    covering = true;
    clearTimeout(coverTimer);
    coverTimer = setTimeout(() => (covering = false), 4000);
  }
  function developed(id: string) {
    onceDrawn?.();
    if (covering && id === frame.id) requestAnimationFrame(() => id === frame.id && (covering = false));
  }
  const around = $derived((wide ? (covering ? [k] : []) : [k - 1, k, k + 1]).filter((i) => list[i]).map((i) => ({ f: list[i], shift: i - k })));

  /** Where the photo stands on the screen; in the crop, where the part that is kept stands. */
  function photo(): Rect {
    const box = track!.getBoundingClientRect();
    const whole = fitted(box, shown.w ? shown.w / shown.h : aspect(frame, draft));
    if (!cropping || !draft.crop) return whole;
    const c = draft.crop;
    return { x: whole.x + c.l * whole.w, y: whole.y + c.t * whole.h, w: (c.r - c.l) * whole.w, h: (c.b - c.t) * whole.h };
  }
  let onceDrawn: (() => void) | null = null;
  /** A change of the room or of the crop: the photo goes to its new place instead of jumping there. */
  function morph(change: () => void) {
    if (!track || wide || !motion(1) || !shown.w) return put(0), change();
    const a = photo(), box0 = track.getBoundingClientRect();
    flushSync(change);
    const box1 = track.getBoundingClientRect(), t = track;
    const run = () => {
      onceDrawn = null;
      clearTimeout(late);
      t.style.transform = "";
      flushSync();
      const box = t.getBoundingClientRect();
      t.style.transformOrigin = "0 0";
      t.animate([{ transform: over(box, photo(), a) }, { transform: "none" }], { duration: 200, easing: EASE });
    };
    const late = setTimeout(run, 150);
    t.style.transform = `translate3d(0, ${(box0.top + box0.bottom - box1.top - box1.bottom) / 2}px, 0)`;
    onceDrawn = run;
  }

  // the hand: sideways to the next frame, which comes along beside it, down to the crop, a tap
  // hides everything but the frame, a held finger shows it before the edit
  let t0: { x: number; y: number; t: number; axis: "" | "x" | "y"; /** the touch caught a move: it is no tap */ caught: boolean } | null = null;
  let hold: ReturnType<typeof setTimeout> | undefined;
  let gliding: (() => void) | null = null;
  const put = (x: number, y = 0) => track && (track.style.transform = x || y ? `translate3d(${x}px, ${y}px, 0)` : "");
  function down(e: PointerEvent) {
    if (cropping || (e.pointerType === "mouse" && wide)) return;
    const caught = !!gliding;
    gliding?.();
    t0 = { x: e.clientX, y: e.clientY, t: e.timeStamp, axis: "", caught };
    hold = setTimeout(() => (before = true), 350);
  }
  function drift(e: PointerEvent) {
    if (!t0 || before) return;
    const dx = e.clientX - t0.x, dy = e.clientY - t0.y;
    if (!t0.axis && Math.hypot(dx, dy) > 10) {
      clearTimeout(hold);
      t0.axis = Math.abs(dx) > Math.abs(dy) ? "x" : "y";
      flushSync(() => (moving = t0!.axis === "x"));
    }
    if (t0.axis === "x") put(list[k + (dx < 0 ? 1 : -1)] ? dx : dx * 0.25);
    else if (t0.axis === "y") put(0, Math.max(0, Math.min(dy, 200)) * 0.3);
  }
  // the neighbours show only while the picture moves
  let moving = $state(false);
  function back() {
    const from = track?.style.transform;
    put(0);
    if (from) track!.animate([{ transform: from }, { transform: "none" }], { duration: motion(180), easing: EASE }).finished.then(() => !gliding && !t0 && (moving = false)).catch(() => {});
    else moving = false;
  }
  function glide(d: 1 | -1, from = 0) {
    gliding?.();
    const g = list[k + d];
    if (!g || !track) return back(), step(d);
    const W = track.clientWidth + 16, ms = motion(Math.max(110, Math.min(200, (W - Math.abs(from)) * 0.6)));
    flushSync(() => (moving = true));
    const go = track.animate([{ transform: `translate3d(${from}px, 0, 0)` }, { transform: `translate3d(${-d * W}px, 0, 0)` }], { duration: ms, easing: EASE, fill: "forwards" });
    put(0);
    // another touch ends the move at once: the hand never waits for it
    gliding = () => {
      gliding = null;
      flushSync(() => {
        cover();
        moving = false;
        move(g);
      });
      go.cancel();
    };
    go.onfinish = () => gliding?.();
  }
  function lift(e: PointerEvent) {
    clearTimeout(hold);
    if (!t0) return;
    const { axis, caught } = t0, dx = e.clientX - t0.x, dy = e.clientY - t0.y, v = dx / Math.max(1, e.timeStamp - t0.t);
    t0 = null;
    if (before) return void (before = false);
    if (axis === "x" && Math.abs(dx) > 30 && (Math.abs(dx) > innerWidth * 0.22 || Math.abs(v) > 0.35)) glide(dx < 0 ? 1 : -1, dx);
    else if (axis === "y" && dy > 90) (put(0), openCrop());
    else if (axis) back();
    else if (!caught) clean = !clean;
  }
  // out of the crop the way one came in, upwards, and what was done stays. Beside the rectangle, or
  // in one with no room to go up or down, any pull up is that; in a rectangle that moves only a
  // flick is, and it leaves the rectangle where it stood
  let up0: { x: number; y: number; t: number; free: boolean; crop: Edit["crop"] } | null = null;
  function cropDown(e: PointerEvent) {
    const el = e.target as Element, c = draft.crop;
    if (!cropping || wide || !e.isPrimary || el.closest(".hd")) return void (up0 = null);
    up0 = { x: e.clientX, y: e.clientY, t: e.timeStamp, free: !el.closest(".crop") || !c || c.b - c.t > 0.995, crop: c && { ...c } };
  }
  function cropDrift(e: PointerEvent) {
    const dy = up0 ? e.clientY - up0.y : 0;
    if (up0?.free) put(0, dy < -8 && -dy > Math.abs(e.clientX - up0.x) ? Math.max(dy, -200) * 0.3 : 0);
  }
  function cropUp(e: PointerEvent) {
    if (!up0) return;
    const { x, y, t, free, crop } = up0, dy = y - e.clientY, ms = e.timeStamp - t;
    up0 = null;
    if (dy > Math.abs(e.clientX - x) * 1.5 && (free ? dy > 70 : dy > 90 && ms < 230)) {
      draft.crop = crop;
      endCrop(true);
    } else if (free) back();
  }
  function lost() {
    clearTimeout(hold);
    before = false;
    t0 = null;
    back();
  }

  // the photo grows out of its tile and goes back into it, the page around it fades
  const CHROME = ".ptop, .panel, .ptabs, .over, .note, .left, .right, .bar, .strip";
  function tileOf(scroll = false): DOMRect | null {
    const tile = document.querySelector(`.cell[data-id="${at}"]`);
    if (scroll) tile?.scrollIntoView({ block: "nearest" });
    const b = tile?.getBoundingClientRect();
    return b && b.bottom > 0 && b.top < innerHeight && b.width ? b : null;
  }
  function between(node: HTMLElement, { out }: { out: boolean }) {
    const ms = motion(out ? 190 : 230), tile = tileOf(out);
    if (!tile || !track || !ms) return { duration: motion(140), css: (t: number) => `opacity: ${t}` };
    const q = out && shown.w && !cropping ? shown.w / shown.h : lastQ;
    flight(track, fitted(track.getBoundingClientRect(), q), tile, ms, out);
    const o = { duration: ms, easing: "linear", fill: (out ? "forwards" : "none") as FillMode };
    node.animate([{ backgroundColor: "rgba(0,0,0,0)" }, { backgroundColor: "#000" }], { ...o, direction: out ? "reverse" : "normal" });
    for (const e of node.querySelectorAll(CHROME)) e.animate([{ opacity: 0 }, { opacity: 1 }], { ...o, direction: out ? "reverse" : "normal" });
    return { duration: ms };
  }
  let lastQ = untrack(() => aspect(frame, draft));

  // a control under the finger leaves only itself and the photo on the screen; the class goes on
  // with the first real move, so a tap and a scroll of the panel change nothing
  let root: HTMLElement;
  let grip: { x: number; y: number; el: Element } | null = null;
  let sliding = false;
  function gripDown(e: PointerEvent) {
    const el = (e.target as Element).closest?.(".sl, .ruler, .cv .box");
    grip = el ? { x: e.clientX, y: e.clientY, el: el.closest(".row, .rs, .cv")! } : null;
  }
  function gripMove(e: PointerEvent) {
    if (!grip || sliding || Math.hypot(e.clientX - grip.x, e.clientY - grip.y) < 4) return;
    sliding = true;
    grip.el.classList.add("live");
    root.classList.add("sliding");
  }
  function gripUp() {
    if (sliding) {
      grip!.el.classList.remove("live");
      root.classList.remove("sliding");
    }
    grip = null;
    sliding = false;
  }
  const status = $derived(before ? "Before the edit" : "");
</script>

{#snippet glyph(name: string)}<svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d={ICONS[name]} /></svg>{/snippet}

{#snippet picture()}
  <div class="pic">
    <div class="track" bind:this={track}>
      <Stage {frame} edit={view} crop={!cropping} {before} bind:shown onhistogram={(h) => (hist = h)} onerror={(m) => (error = m)} ondrawn={developed} busy={() => !wide && (!!t0?.axis || !!gliding)} />
      {#each around as { f, shift } (f.id)}<Peek frame={f} edit={first(f)} {shift} on={shift ? moving : covering} wait={shift ? 350 : 1500} quiet={() => !sliding && !t0 && !gliding} />{/each}
      {#if cropping && !before && shown.w}
        <Cropper bind:crop={draft.crop} {ratio} w={shown.w} h={shown.h} onend={() => cropped()} />
      {/if}
    </div>
    {#if error}<div class="err">{error}</div>{/if}
    {#if !clean && !cropping}
      <div class="over" onpointerdown={(e) => e.stopPropagation()} onpointerup={(e) => e.stopPropagation()} role="presentation">
        <Decide keep={frame.keep} set={setDecision} />
        {#if !wide}<div class="geo"><div class="turnbtns glass" role="group" aria-label="Rotate"><button aria-label="Rotate left" onclick={() => turnNow(3)}>{@render glyph("turnl")}</button><button aria-label="Rotate right" onclick={() => turnNow(1)}>{@render glyph("turnr")}</button></div><button class={["cropbtn glass", (draft.angle !== 0 || draft.crop) && "ch"]} aria-label="Crop" onclick={openCrop}>{@render glyph("crop")}</button></div>{/if}
      </div>
    {/if}
    {#if status}<div class="note">{status}</div>{/if}
    {#if toast}<div class="toast">{toast}</div>{/if}
  </div>
{/snippet}

{#snippet ratios()}
  <div class="ratios">
    {#each RATIOS as [name, q] (name)}
      <button class={["ratio", (q === null ? ratio === null && (name === "Original") === (draft.crop === null) : ratio === q) && "on"]} onclick={() => pickRatio(name, q)}>{name}</button>
    {/each}
  </div>
{/snippet}

{#snippet turns()}
  <div class="turns">
    <IconButton label="Turn left" size={44} onclick={() => turn(3)}>{@render glyph("turnl")}</IconButton>
    <div class="level">
      <RulerSlider value={draft.angle} min={-15} max={15} step={0.1} compact={!wide} show={(v) => `${v > 0 ? "+" : ""}${v.toFixed(1)}°`} input={(v) => (draft.angle = v)} commit={(v) => ((draft.angle = v), cropped())} />
    </div>
    <IconButton label="Turn right" size={44} onclick={() => turn(1)}>{@render glyph("turnr")}</IconButton>
  </div>
{/snippet}

{#snippet cropTools()}<div class="crop-tools">{@render ratios()}{@render turns()}</div>{/snippet}

{#snippet amount()}
  {#if draft.look}
    <div class="amount">
      <SliderRow line={!wide} reset={100} label={lookInfo?.name ?? lookName(draft.look.key)} value={draft.look.amount} min={0} max={200} step={1} track="linear-gradient(90deg,#2a2a2a,#d9d9d9)" show={(v) => String(Math.round(v))}
        input={(v) => (draft.look = { ...draft.look!, amount: v })} commit={(v) => ((draft.look = { ...draft.look!, amount: v }), commit())} />
      <button class={["eye", off.filter && "shut"]} title="Show the frame without the filter" aria-label="Filter on or off" aria-pressed={!off.filter} onclick={() => (off.filter = !off.filter)}>{@render glyph(off.filter ? "eyeoff" : "eye")}</button>
    </div>
  {:else}<div class="amount none">No filter</div>{/if}
{/snippet}

{#snippet stepper()}
  <div class="stepper">
    <button onclick={() => brighter(-0.5)} aria-label="Half a stop darker">−</button>
    <span title="Exposure of this frame">{@render glyph("exposure")}{show("exposure", draft.exposure) || "0.00"}</span>
    <button onclick={() => brighter(0.5)} aria-label="Half a stop lighter">+</button>
  </div>
{/snippet}

{#snippet rollLook()}
  {#if dress}<button class={["forroll", wears !== null && wears === lookKey && "is"]} disabled={!wears || wears === lookKey} onclick={() => (asking = true)}>{wears && wears === lookKey ? "The roll's look" : "Use for the roll"}</button>{/if}
{/snippet}

{#snippet films()}<Gallery shelves={filmShelves} {wide} at={untrack(() => lookInfo?.group ?? "")} onseen={(n) => (seenFilms = saw(seenFilms, n))} />{/snippet}
{#snippet presetList()}<Gallery shelves={presetShelves} {wide} onseen={(n) => (seenPresets = saw(seenPresets, n))} />{/snippet}

{#snippet historyList()}
  {#each steps as s, i (s.n)}
    <HistoryStep label={s.label} at={time(s.at)} current={i === 0} onclick={() => restore(s.edit, `Back to: ${s.label}`)} />
  {/each}
  {#if !steps.length}<p class="muted small">Nothing has been changed yet.</p>{/if}
{/snippet}

{#snippet head(s: string)}
  <div class="head">
    <button class="fold" onclick={() => fold(s)} aria-expanded={!!open[s]}><i>{open[s] ? "▾" : "▸"}</i> {PANEL[s]}</button>
    {#if changedIn(s)}
      <button class="rs" onclick={() => resetSection(s)}>Reset</button>
      <button class={["eye", off[s] && "shut"]} title="Show the frame without this section" aria-label="{PANEL[s]} on or off" aria-pressed={!off[s]} onclick={() => (off[s] = !off[s])}>{@render glyph(off[s] ? "eyeoff" : "eye")}</button>
    {/if}
  </div>
{/snippet}

{#snippet sliders(section: string)}
  {#each CONTROLS.filter((c) => c.section === section) as c (c.key)}
    <SliderRow line={!wide} label={c.label} value={draft[c.key] ?? 0} min={c.min} max={c.max} step={c.step} track={c.track} show={showOf(c)}
      input={(v) => set(c.key, v)} commit={(v) => (set(c.key, v), commit())} />
  {/each}
{/snippet}

{#snippet mixerTool()}
  <Swatches mixer={draft.mixer} bind:value={hue} />
  {#each BANDS as [name], i (name)}
    <SliderRow line={!wide} label={name} value={draft.mixer?.[hue]?.[i] ?? 0} min={-100} max={100} step={1} track={bandTrack(hue, i)} show={signed} input={(v) => setMix(hue, i, v)} commit={(v) => (setMix(hue, i, v), commit())} />
  {/each}
{/snippet}

{#snippet calibTool()}
  {#each CALIB as c, i (c)}
    {#if wide && CALIB_NAMES[c][0] !== CALIB_NAMES[CALIB[i - 1]]?.[0]}<div class="caps pg">{CALIB_NAMES[c][0]}</div>{/if}
    <SliderRow line={!wide} label={wide ? CALIB_NAMES[c][1] : `${CALIB_NAMES[c][0].replace(" Primary", "")} ${CALIB_NAMES[c][1].slice(0, 3).toLowerCase()}`} value={draft.calib?.[c] ?? 0} min={-100} max={100} step={1} track={CALIB_NAMES[c][2]} show={signed} input={(v) => setCal(c, v)} commit={(v) => (setCal(c, v), commit())} />
  {/each}
{/snippet}

<div class={["ed", wide ? "wide" : "phone", clean && "clean", cropping && "cropping"]} bind:this={root} in:between={{ out: false }} out:between={{ out: true }}
  onpointerdowncapture={gripDown} onpointermovecapture={gripMove} onpointerupcapture={gripUp} onpointercancelcapture={gripUp} role="presentation">
  {#if wide}
    {#if !clean}
      <aside class="left">
        <Segmented options={[{ key: "presets", label: "Presets" }, { key: "history", label: "History" }]} bind:value={leftTab} />
        {#if leftTab === "presets"}{@render stepper()}{@render rollLook()}{@render presetList()}{:else}<div class="scroll">{@render historyList()}</div>{/if}
      </aside>
    {/if}
    <main class="center">
      {#if !clean}
        <div class="bar">
          <div class="acts">
            <Button kind="ghost" small onclick={close}>‹ Roll</Button>
            <span class="muted small">{k + 1} of {list.length}, {frame.name}</span>
          </div>
          <div class="acts">
            <IconButton label="Undo (Ctrl+Z)" onclick={doUndo} dim={!undo.length}>{@render glyph("undo")}</IconButton>
            <IconButton label="Redo (Ctrl+Shift+Z)" onclick={doRedo} dim={!redo.length}>{@render glyph("redo")}</IconButton>
            <IconButton label="Rotate left ([)" onclick={() => turnNow(3)}>{@render glyph("turnl")}</IconButton>
            <IconButton label="Rotate right (])" onclick={() => turnNow(1)}>{@render glyph("turnr")}</IconButton>
            <IconButton label="Crop (R)" on={cropping} onclick={() => (cropping ? endCrop(true) : openCrop())}>{@render glyph("crop")}</IconButton>
            <button class="hold" onpointerdown={() => (before = true)} onpointerup={() => (before = false)} onpointerleave={() => (before = false)}>Before \</button>
            <button class="hold" onclick={() => (clean = true)} title="Only the frame">Full F</button>
          </div>
        </div>
      {/if}
      <div class="frame" role="presentation">{@render picture()}</div>
      {#if !clean}
        {#if cropping}<div class="under">{@render cropTools()}</div>{/if}
        <Filmstrip {list} current={frame} go={move} h={84} />
      {/if}
    </main>
    {#if !clean}
      <aside class="right">
        <Histogram data={hist} info="" />
        <Segmented options={[{ key: "adjust", label: "Adjust" }, { key: "filters", label: "Filters" }, ...(narrow ? [{ key: "presets" as const, label: "Presets" }] : [])]} bind:value={rightTab} />
        {#if rightTab === "filters"}
          {@render amount()}{@render films()}
        {:else if rightTab === "presets" && narrow}
          {@render stepper()}{@render rollLook()}{@render presetList()}
        {:else}
          <div class="scroll">
            <div class="sect">{@render head("light")}{#if open.light}{@render sliders("light")}{/if}</div>
            <div class="sect">{@render head("color")}{#if open.color}{@render sliders("color")}{/if}</div>
            <div class="sect">{@render head("effects")}{#if open.effects}{@render sliders("effects")}{/if}</div>
            <div class="sect">{@render head("curve")}{#if open.curve}<CurveEditor curve={draft.curve} {hist} height={220} input={setCurve} commit={() => commit()} />{/if}</div>
            <div class="sect">{@render head("mixer")}{#if open.mixer}{@render mixerTool()}{/if}</div>
            <div class="sect">{@render head("calib")}{#if open.calib}{@render calibTool()}{/if}</div>
            <div class="foot"><Button kind="ghost" small onclick={resetAll}>Reset all</Button></div>
          </div>
        {/if}
      </aside>
    {/if}
  {:else}
    {#if !clean && !cropping}
      <div class="ptop">
        <button class="ic home" onclick={close} aria-label="Back to the roll">{@render glyph("back")}</button>
        <button class={["count", strip && "on"]} onclick={() => (strip = !strip)} aria-expanded={strip} aria-label="Frames of the roll">{@render glyph("film")}{k + 1} / {list.length}</button>
        <div class="acts">
          <button class="ic" disabled={!undo.length} onclick={doUndo} aria-label="Undo">{@render glyph("undo")}</button>
          <button class="ic" disabled={!redo.length} onclick={doRedo} aria-label="Redo">{@render glyph("redo")}</button>
          <button class="ic" onpointerdown={() => (before = true)} onpointerup={() => (before = false)} onpointercancel={() => (before = false)} onpointerleave={() => (before = false)} aria-label="Hold to see before the edit">{@render glyph("before")}</button>
          <button class="ic" onclick={() => (menu = true)} aria-label="More">{@render glyph("more")}</button>
        </div>
      </div>
      {#if strip}<div in:fly={{ y: -20, duration: motion(160) }}><Filmstrip {list} current={frame} go={(f) => ((strip = false), move(f))} h={76} /></div>{/if}
    {/if}
    <div class="frame" onpointerdown={down} onpointermove={drift} onpointerup={lift} onpointercancel={lost} onpointerdowncapture={cropDown} onpointermovecapture={cropDrift} onpointerupcapture={cropUp} onpointercancelcapture={() => up0 && ((up0 = null), back())} role="presentation">{@render picture()}</div>
    {#if !clean && !cropping}
      {#if !folded}
        <div class={["panel", (tool === "presets" || tool === "filters") && "flush"]} in:fly={{ y: 60, duration: motion(180), easing: cubicOut }}>
          <div class="phead">
            {#if tool === "filters"}{@render amount()}
            {:else}
              {#if tool === "presets" && dress}{@render rollLook()}{:else}<b>{TITLE[tool]}</b>{/if}
              {#if tool === "presets"}{@render stepper()}
              {:else if tool === "light"}<button class={["open", changedIn("curve") && "ch"]} onclick={() => (tool = "curve")}>{@render glyph("curve")}Curve</button>
              {:else if tool === "color"}
                <button class={["open", changedIn("mixer") && "ch"]} onclick={() => (tool = "mixer")}>{@render glyph("mixer")}Mixer</button>
                <button class={["open", changedIn("calib") && "ch"]} onclick={() => (tool = "calib")}>{@render glyph("calib")}Calibration</button>
              {:else if PARENT[tool]}
                {#if tool !== "curve" && changedIn(tool)}<button class="open" onclick={() => resetSection(tool)}>Reset</button>{/if}
                <button class="open done" onclick={() => (tool = PARENT[tool]!)}>Done</button>
              {/if}
            {/if}
          </div>
          <div class="pbody">
            {#if tool === "light" || tool === "color" || tool === "effects"}{@render sliders(tool)}
            {:else if tool === "curve"}<CurveEditor curve={draft.curve} {hist} height={160} input={setCurve} commit={() => commit()} />
            {:else if tool === "mixer"}{@render mixerTool()}
            {:else if tool === "calib"}{@render calibTool()}
            {:else if tool === "filters"}{@render films()}
            {:else if tool === "presets"}{@render presetList()}
            {:else}{@render historyList()}{/if}
          </div>
        </div>
      {/if}
      <nav class="ptabs">
        {#each PHONE_TOOLS as t (t.key)}
          <button class={[home === t.key && !folded && "on"]} onclick={() => pickTool(t.key)} aria-expanded={home === t.key && !folded}>{@render glyph(t.icon)}{t.label}{#if touchedIn(t.key)}<i></i>{/if}</button>
        {/each}
      </nav>
    {:else if cropping}
      <div class="pcrop" in:fly={{ y: 40, duration: motion(160), easing: cubicOut }}>
        {@render turns()}
        <div class="cropend">
          <button class="ic" aria-label="Cancel the crop" onclick={() => endCrop(false)}>{@render glyph("cross")}</button>
          {@render ratios()}
          <button class="ic yes" aria-label="Keep the crop" onclick={() => endCrop(true)}>{@render glyph("tick")}</button>
        </div>
      </div>
    {/if}
  {/if}
</div>

<Sheet open={menu} close={() => (menu = false)} title={frame.name}>
  <p class="info">{frame.w} × {frame.h}</p>
  <button class="mi" onclick={() => ((menu = false), (tool = "history"), (folded = false))}>History</button>
  <button class="mi" onclick={() => ((menu = false), resetAll())}>Reset all</button>
</Sheet>

<Sheet open={asking} close={() => (asking = false)} title="Use this look for the roll?">
  <p class="info">{followers ? `${followers} ${followers === 1 ? "photo" : "photos"} without an edit of ${followers === 1 ? "its" : "their"} own ${followers === 1 ? "changes" : "change"} into it.` : "Every photo here has an edit of its own."} {list.length - followers ? `${list.length - followers} edited by hand ${list.length - followers === 1 ? "stays" : "stay"} as ${list.length - followers === 1 ? "it is" : "they are"}.` : ""} Photos you load into this roll later begin with it. Turns and crops stay.</p>
  <button class="mi go" onclick={() => ((asking = false), dress?.(settingsOf($state.snapshot(draft) as Edit), frame.since))}>Use for the roll</button>
  <button class="mi" onclick={() => (asking = false)}>Not now</button>
</Sheet>

<style>
  .forroll { flex: none; min-height: 44px; padding: 0 16px; border: 1px solid var(--line); border-radius: 12px; background: none; font-size: 15px; white-space: nowrap; } .forroll:disabled { color: var(--faint); cursor: default; } .forroll.is { color: var(--acc); border-color: transparent; padding: 0; }
  .phead .forroll { margin-right: auto; }
  .wide .forroll { min-height: 34px; font-size: 13px; margin: 8px 0; } .go { color: var(--acc); font-weight: 600; }
  .ed { position: fixed; inset: 0; background: #000; z-index: 30; }
  .pic { position: absolute; inset: 0; }
  .track { position: absolute; inset: 0; }
  .toast { position: absolute; left: 50%; top: 45%; transform: translate(-50%, -50%); background: rgba(30, 30, 30, .92); padding: 8px 16px; border-radius: 18px; font-size: 14px; }
  .err, .note { position: absolute; left: 50%; top: 8px; transform: translateX(-50%); background: rgba(0, 0, 0, .7); padding: 4px 10px; border-radius: 10px; font-size: 12px; white-space: nowrap; pointer-events: none; color: #d4d4d4; }
  .err { color: var(--rej); top: 40px; }
  .over { position: absolute; left: 0; right: 0; bottom: 10px; display: flex; justify-content: center; pointer-events: none; }
  .over > :global(*) { pointer-events: auto; }
  .small { font-size: 12px; }
  .hold { background: none; border: 1px solid var(--line); border-radius: 14px; padding: 4px 12px; font-size: 13px; color: var(--dim); user-select: none; touch-action: none; }
  .hold:disabled { opacity: .4; }
  .hold:active { color: var(--fg); border-color: var(--fg); }

  /* desktop */
  .wide { display: grid; grid-template-columns: 260px minmax(0, 1fr) 320px; }
  .wide.clean { grid-template-columns: 1fr; }
  @media (min-width: 1900px) { .wide:not(.clean) { grid-template-columns: 300px minmax(0, 1fr) 380px; } }
  @media (max-width: 1180px) { .wide:not(.clean) { grid-template-columns: minmax(0, 1fr) 300px; } .left { display: none !important; } }
  .left, .right { background: var(--panel); display: flex; flex-direction: column; min-height: 0; padding: 10px; gap: 10px; }
  .left { border-right: 1px solid var(--hair); }
  .right { border-left: 1px solid var(--hair); }
  .scroll { overflow: auto; flex: 1; min-height: 0; }
  .center { display: flex; flex-direction: column; min-width: 0; }
  .bar { display: flex; align-items: center; justify-content: space-between; gap: 8px; padding: 8px 10px; }
  .acts { display: flex; align-items: center; gap: 4px; }
  .wide .frame { position: relative; flex: 1; margin: 4px 16px 10px; min-height: 0; }
  .clean .frame { margin: 0 !important; background: #000; }
  .under { padding: 0 16px 14px; max-width: 640px; margin: 0 auto; width: 100%; }
  .sect { border-top: 1px solid var(--hair); padding: 8px 0; }
  .head { display: flex; align-items: center; gap: 6px; margin-bottom: 4px; }
  .wide :global(.seg) { display: flex; flex: none; } .wide :global(.seg button) { flex: 1; }
  .fold { background: none; border: 0; padding: 0; font-weight: 600; font-size: 13px; flex: 1; text-align: left; }
  .eye { flex: none; display: grid; place-items: center; background: none; border: 0; padding: 0; color: var(--dim); touch-action: manipulation; }
  .eye :global(svg) { width: 17px; height: 17px; }
  .phone .eye { width: 48px; height: 52px; margin-right: -10px; } .phone .eye :global(svg) { width: 25px; height: 25px; }
  .eye.shut { color: var(--acc); }
  .rs { background: none; border: 0; color: var(--dim); font-size: 12px; }
  .fold i { font-style: normal; color: var(--dim); }
  .foot { padding: 8px 0; text-align: right; }

  /* phone */
  .phone { display: flex; flex-direction: column; }
  .ptop { position: relative; z-index: 1; display: flex; align-items: center; justify-content: space-between; padding: calc(env(safe-area-inset-top) + 2px) 4px 0; }
  .ptop .acts { gap: 0; }
  /* inside Telegram: its Back is above, and ours stand under its own buttons, 48 px apart from the edge */
  :global(.tg) .ptop { padding: 0 0 0 12px; }
  :global(.tg) .ptop .home { display: none; }
  :global(.tg) .ptop .ic { width: 48px; }
  .ic { width: 50px; height: 52px; border: 0; padding: 0; background: none; display: inline-flex; align-items: center; justify-content: center; touch-action: manipulation; user-select: none; }
  .ic :global(svg) { width: 26px; height: 26px; }
  .ic:disabled { opacity: .3; }
  .ic:active, .ptabs button:active, .open:active, .cropbtn:active { opacity: .55; }
  .count { height: 42px; padding: 0 14px; border-radius: 21px; border: 1px solid var(--line); background: none; font-size: 15px; color: var(--dim); display: inline-flex; align-items: center; gap: 7px; font-variant-numeric: tabular-nums; }
  .count.on { color: var(--acc); border-color: var(--acc); }
  .phone .frame { position: relative; flex: 1; min-height: 0; margin: 2px 0 4px; touch-action: none; user-select: none; }
  .cropbtn { flex: none; width: 54px; height: 54px; padding: 0; border-radius: 50%; display: grid; place-items: center; touch-action: manipulation; }
  .geo { display: flex; gap: 8px; } .turnbtns { display: flex; height: 54px; border-radius: 27px; }
  .turnbtns button { width: 54px; height: 52px; padding: 0; border: 0; background: none; display: grid; place-items: center; touch-action: manipulation; } .turnbtns button:active { opacity: .55; }
  .turnbtns :global(svg), .cropbtn :global(svg) { width: 26px; height: 26px; }
  .phone .over { left: 10px; right: 10px; justify-content: space-between; }
  .cropbtn.ch { color: var(--acc); }
  /* room at the sides: the corners stay off the edges, where Android takes a swipe for Back */
  .phone.cropping .frame { margin: calc(env(safe-area-inset-top) + 14px) 22px 14px; }
  .pcrop { position: relative; z-index: 1; background: #000; padding: 0 6px calc(env(safe-area-inset-bottom) + 8px); display: flex; flex-direction: column; gap: 8px; }
  .cropend { display: flex; align-items: center; gap: 4px; }
  .cropend .ratios { flex: 1; min-width: 0; gap: 8px; padding: 0 10px; mask-image: linear-gradient(90deg, transparent, #000 14px, #000 calc(100% - 22px), transparent); }
  .cropend .ratio { height: 48px; border-radius: 12px; padding: 0 15px; font-size: 16px; }
  .cropend .ratio.on { color: var(--acc); }
  .cropend .ic { flex: none; width: 56px; height: 56px; border: 1px solid var(--line); border-radius: 50%; }
  .cropend .ic :global(svg) { width: 28px; height: 28px; }
  .cropend .yes { color: var(--acc); border-color: var(--acc); }
  .phone .turns :global(.i) { width: 56px !important; height: 56px !important; } .phone .turns :global(svg) { width: 26px; height: 26px; }
  /* one height for every tool, so the picture stays where it is */
  .panel { position: relative; z-index: 1; background: #000; height: 312px; display: flex; flex-direction: column; border-top: 1px solid var(--hair); }
  @media (max-height: 760px) { .panel { height: 268px; } }
  .phead { display: flex; align-items: center; gap: 8px; height: 54px; flex: none; padding: 0 14px; }
  .phead b { flex: 1; font-size: 17px; font-weight: 600; }
  .open { height: 42px; padding: 0 15px; border: 1px solid var(--line); border-radius: 12px; background: none; font-size: 15px; display: inline-flex; align-items: center; gap: 6px; }
  .open :global(svg) { width: 19px; height: 19px; }
  .open.ch { border-color: var(--acc); color: var(--acc); }
  .open.done { border-radius: 21px; }
  .pbody { flex: 1; min-height: 0; overflow: hidden auto; padding: 0 14px 6px; scrollbar-width: none; }
  .pbody::-webkit-scrollbar { display: none; }
  .flush .pbody { padding: 0; display: flex; flex-direction: column; overflow: hidden; }
  .ptabs { position: relative; z-index: 1; background: #000; display: grid; grid-template-columns: repeat(5, 1fr); border-top: 1px solid var(--hair); padding: 0 4px calc(env(safe-area-inset-bottom) + 4px); }
  .ptabs button { position: relative; background: none; border: 0; height: 64px; padding: 0; font-size: 13px; font-weight: 500; color: var(--dim); display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 4px; touch-action: manipulation; }
  .ptabs :global(svg) { width: 26px; height: 26px; }
  .ptabs button.on { color: var(--fg); box-shadow: inset 0 2px 0 var(--acc); }
  .ptabs i { position: absolute; left: calc(50% + 14px); top: 9px; width: 7px; height: 7px; border-radius: 50%; background: var(--acc); }
  .info { font-size: 13px; color: var(--dim); margin: 0 0 8px; line-height: 1.5; }
  .mi { display: flex; justify-content: space-between; align-items: center; width: 100%; height: 56px; border: 0; border-top: 1px solid var(--hair); background: none; text-align: left; font-size: 15px; padding: 0 2px; }
  .mi:disabled { opacity: .4; }

  /* the tool that comes in place of another; a quiet moment, nothing is laid out for it */
  .phead, .pbody { animation: come .16s both; }
  @keyframes come { from { opacity: 0; } }

  /* shared tools */
  .crop-tools { display: flex; flex-direction: column; gap: 8px; }
  .ratios { display: flex; gap: 6px; overflow-x: auto; scrollbar-width: none; }
  .ratios::-webkit-scrollbar { display: none; }
  .ratio { height: 38px; flex: none; background: none; border: 1px solid var(--line); border-radius: 8px; padding: 6px 10px; font-size: 13px; }
  .ratio.on { border-color: var(--acc); color: var(--acc); }
  .turns { display: flex; align-items: center; gap: 6px; }
  .level { flex: 1; min-width: 0; }
  .amount { display: flex; align-items: center; gap: 8px; font-size: 13px; flex: 1; min-width: 0; min-height: 28px; --label: 116px; }
  .amount > :global(.row) { flex: 1; min-width: 0; }
  .wide .amount { flex: none; align-items: flex-start; } .wide .amount .eye { margin-top: 5px; }
  .amount.none { color: var(--dim); }
  .stepper { display: flex; align-items: center; justify-content: space-between; border: 1px solid var(--line); border-radius: 10px; height: 34px; flex: none; }
  .stepper button { width: 44px; height: 32px; border: 0; background: none; font-size: 18px; line-height: 1; }
  .phone .stepper { height: 44px; border-radius: 12px; } .phone .stepper button { width: 54px; height: 42px; font-size: 24px; } .phone .stepper span { font-size: 16px; }
  .stepper span { display: inline-flex; align-items: center; gap: 6px; font-size: 13px; font-variant-numeric: tabular-nums; min-width: 68px; justify-content: center; }
  .stepper :global(svg) { width: 15px; height: 15px; color: var(--dim); }
  .pg { margin: 14px 0 6px; }
</style>

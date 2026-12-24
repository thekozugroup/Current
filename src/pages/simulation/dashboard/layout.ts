/** The arrangement of the Overview's widgets: which there are, at which size, in which order. */
import { LIMITS } from "../../../api/limits";
import type { StoredLayout } from "../../../state/preferences";
import type { Subject, Topic } from "../words/subject";

export type WidgetSize = "small" | "medium" | "large";
/** There is a widget for each subject. */
export type WidgetKind = Subject;

/** One widget of the dashboard. */
export interface Widget extends Topic {
  size: WidgetSize;
}

export const sizeNames: Record<WidgetSize, string> = { small: "Small", medium: "Medium", large: "Large" };

interface KindFacts {
  name: string;
  sizes: readonly WidgetSize[];
  /** One line on what it shows, for the gallery. An outcome is called by its question, which says it. */
  about?: string;
}

const facts: Record<WidgetKind, KindFacts> = {
  support: { name: "Support", sizes: ["small", "medium"], about: "The share of people who support the statement." },
  sentiment: { name: "Sentiment", sizes: ["small", "medium", "large"], about: "How people feel about it, from negative to positive." },
  agreement: { name: "Agreement", sizes: ["small", "medium"], about: "How close people\u2019s views are to each other." },
  changed: { name: "Minds changed", sizes: ["small", "medium", "large"], about: "How many people ended with another view." },
  opinion: { name: "Opinion over rounds", sizes: ["medium", "large"], about: "How views moved, round by round." },
  decisions: { name: "Decisions", sizes: ["small", "medium"] },
  themes: { name: "Core themes", sizes: ["small", "medium", "large"], about: "The reasons people gave, from their posts." },
  tone: { name: "Tone", sizes: ["small", "medium"], about: "The emotions people reported." },
  segments: { name: "Segments", sizes: ["small", "medium", "large"], about: "How the groups of people differ." },
  voices: { name: "Leading voices", sizes: ["small", "medium", "large"], about: "The people others answered and reacted to most." },
  posts: { name: "Notable posts", sizes: ["medium", "large"], about: "The posts that drew the most reactions." },
  activity: { name: "Activity", sizes: ["small", "medium"], about: "How much people posted and replied." },
  trust: { name: "Checks", sizes: ["small", "medium", "large"], about: "Problems found in the run, if any." },
  report: { name: "Report", sizes: ["medium", "large"], about: "The written summary and its findings." },
  run: { name: "Run details", sizes: ["small", "medium"], about: "The model, the calls and the time the run took." },
};
export const widgetKinds = Object.keys(facts) as WidgetKind[];

export const kindName = (kind: WidgetKind): string => facts[kind].name;
export const kindAbout = ({ kind, outcome }: Topic): string | undefined =>
  kind === "decisions" && outcome === null ? "The answers to all your outcomes." : facts[kind].about;

/** The sizes a widget comes in, the smallest first. Every outcome together only fits the largest. */
export const sizesOf = ({ kind, outcome }: Topic): readonly WidgetSize[] =>
  kind === "decisions" && outcome === null ? ["large"] : facts[kind].sizes;

/** The size a widget has when it is added. */
export function firstSize(widget: Topic): WidgetSize {
  const sizes = sizesOf(widget);
  return sizes.includes("medium") ? "medium" : sizes[0];
}

/** What tells a widget from the others. Only Decisions can be there more than once, once for each setting. */
export const widgetId = ({ kind, outcome }: Topic): string =>
  kind === "decisions" ? `decisions-${outcome === null ? "all" : outcome + 1}` : kind;

const widget = (kind: WidgetKind, size: WidgetSize): Widget => ({ kind, size, outcome: null });

/** The arrangement nobody has changed: the answer in words first, then the figures behind it. */
export const defaultLayout: readonly Widget[] = [
  widget("report", "medium"),
  widget("support", "small"),
  widget("sentiment", "small"),
  widget("opinion", "large"),
  widget("changed", "small"),
  widget("agreement", "small"),
  widget("decisions", "large"),
  widget("themes", "medium"),
  widget("tone", "small"),
  widget("trust", "small"),
  widget("segments", "medium"),
  widget("voices", "medium"),
  widget("posts", "medium"),
  widget("activity", "small"),
  widget("run", "small"),
];

/** The widgets that take their other size in a grid of so many columns, so that it has no hole. */
const resized: Record<number, readonly WidgetKind[]> = {
  3: ["segments", "voices"],
  4: ["support", "sentiment"],
  5: ["segments"],
  6: ["segments", "voices"],
  7: ["support", "sentiment"],
  8: ["segments", "voices"],
};
const others: Partial<Record<WidgetSize, WidgetSize>> = { small: "medium", medium: "small" };
/** The same widget in its other size, or as it is when it has none. */
function inOtherSize(one: Widget): Widget {
  const size = others[one.size];
  return size && sizesOf(one).includes(size) ? { ...one, size } : one;
}

/** At most this many widgets take another size to close holes. */
const MOST_RESIZED = 3;

/** What of the default a simulation does not fill. */
export interface Unfilled {
  /** Drawn at another size than they have, as they show too little for it. */
  drawn: Partial<Record<WidgetKind, WidgetSize>>;
  /** The ids of those not drawn, as this simulation has nothing to show in them, or not yet. */
  gone: readonly string[];
}

/**
 * The arrangement for `columns` columns while nobody has made one of their own. Around the widgets that a simulation
 * does not fill, a few of the others take their other size where that closes the holes.
 */
export function defaultFor(columns: number, { drawn, gone }: Unfilled = { drawn: {}, gone: [] }): Widget[] {
  const start = defaultLayout.map((one) => (resized[columns]?.includes(one.kind) ? inOtherSize(one) : one));
  const holes = (layout: readonly Widget[]): number => {
    const sizes = layout.filter((one) => !gone.includes(widgetId(one))).map(({ kind, size }) => drawn[kind] ?? size);
    const units = sizes.reduce((sum, size) => sum + spanOf(size).columns * spanOf(size).rows, 0);
    return place(sizes, columns).rows * columns - units;
  };
  let best = start;
  let least = holes(start);
  const change = (layout: Widget[], from: number, left: number): void => {
    for (let at = from; at < layout.length && least > 0; at++) {
      const one = layout[at];
      const other = inOtherSize(one);
      // The report leads the page at the size that shows its headline.
      if (other === one || one.kind === "report" || drawn[one.kind] || gone.includes(widgetId(one))) continue;
      const next = layout.map((kept, index) => (index === at ? other : kept));
      const free = holes(next);
      if (free < least) [best, least] = [next, free];
      if (left > 1) change(next, at + 1, left - 1);
    }
  };
  // Fewer changes first.
  for (let count = 1; count <= MOST_RESIZED && least > 0; count++) change(start, 0, count);
  return best;
}

export const sameUnfilled = (one: Unfilled | null, other: Unfilled | null): boolean => JSON.stringify(one) === JSON.stringify(other);

/** What names an arrangement: the one somebody made, or the default for so many columns. */
export const nameOfLayout = (own: readonly Widget[] | null, columns: number): string =>
  own ? own.map((one) => `${widgetId(one)}/${one.size}`).join() : `${columns} columns`;

/** An arrangement that is on screen, with what it followed. */
export interface Arranged {
  /** The name of the one it was made from. */
  from: string;
  gone: readonly string[];
  layout: Widget[];
}

/**
 * The arrangement for a page that has shown `before`: what is on screen stays where it is, and what has got its data
 * since comes after it. With the same gaps it is the same. `own` is what somebody made, or `null` for the default. After
 * a change to it, or for the default in another number of columns, everything has another place, so it starts over.
 */
export function arrangedAfter(before: Arranged | null, own: Widget[] | null, columns: number, unfilled: Unfilled): Arranged {
  const from = nameOfLayout(own, columns);
  const { gone } = unfilled;
  if (before?.from === from && JSON.stringify(before.gone) === JSON.stringify(gone)) return before;
  const layout = own ?? defaultFor(columns, unfilled);
  if (before?.from !== from) return { from, gone, layout };
  const wasGone = (one: Widget) => before.gone.includes(widgetId(one));
  const late = layout.filter(wasGone);
  const isGone = (one: Widget) => gone.includes(widgetId(one));
  return {
    from,
    gone,
    layout: [...before.layout.filter((one) => !wasGone(one)), ...late.filter((one) => !isGone(one)), ...late.filter(isGone)],
  };
}

/* Placement */

export const GAP = 16;
export const MIN_UNIT = 164;
const MIN_COLUMNS = 2;
const MAX_COLUMNS = 8;

/** As many columns as fit, none narrower than `least`, and how wide each is when together they fill `width`. */
export function columnsFor(width: number, least = MIN_UNIT): { columns: number; unit: number } {
  const fitting = Math.floor((width + GAP) / (least + GAP));
  const columns = Math.min(MAX_COLUMNS, Math.max(MIN_COLUMNS, fitting));
  return { columns, unit: (width - GAP * (columns - 1)) / columns };
}

/** How many units a size takes. */
export const spanOf = (size: WidgetSize): { columns: number; rows: number } => ({
  columns: size === "small" ? 1 : 2,
  rows: size === "large" ? 2 : 1,
});

export interface Place {
  column: number;
  row: number;
}

/** Puts each widget, in order, at the first free place it fits: rows from the top, columns from the left. */
export function place(sizes: readonly WidgetSize[], columns: number): { places: Place[]; rows: number } {
  const taken = new Set<number>();
  const at = (column: number, row: number) => row * columns + column;
  let rows = 0;
  const places = sizes.map((size) => {
    const span = spanOf(size);
    const cells = (column: number, row: number) =>
      Array.from({ length: span.rows * span.columns }, (_, index) =>
        at(column + (index % span.columns), row + Math.floor(index / span.columns)),
      );
    for (let row = 0; ; row++) {
      for (let column = 0; column + span.columns <= columns; column++) {
        const wanted = cells(column, row);
        if (wanted.some((cell) => taken.has(cell))) continue;
        for (const cell of wanted) taken.add(cell);
        rows = Math.max(rows, row + span.rows);
        return { column, row };
      }
    }
  });
  return { places, rows };
}

/* Changes. Each gives a new layout and leaves the old one as it was. */

const indexOf = (layout: readonly Widget[], id: string): number => layout.findIndex((one) => widgetId(one) === id);

export const removeWidget = (layout: readonly Widget[], id: string): Widget[] =>
  layout.filter((one) => widgetId(one) !== id);

/** Adds a widget at the end, unless it is there already. */
export const addWidget = (layout: readonly Widget[], added: Widget): Widget[] =>
  indexOf(layout, widgetId(added)) >= 0 ? [...layout] : [...layout, added];

export const resizeWidget = (layout: readonly Widget[], id: string, size: WidgetSize): Widget[] =>
  layout.map((one) => (widgetId(one) === id && sizesOf(one).includes(size) ? { ...one, size } : one));

/** Puts a widget just before or after another one. */
export function moveWidget(layout: readonly Widget[], id: string, target: string, side: "before" | "after"): Widget[] {
  const moved = layout[indexOf(layout, id)];
  if (!moved || id === target || indexOf(layout, target) < 0) return [...layout];
  const rest = removeWidget(layout, id);
  rest.splice(indexOf(rest, target) + (side === "after" ? 1 : 0), 0, moved);
  return rest;
}

/** The widgets of `layout` in the order they have in `like`, which has the same ones. */
export const inOrderOf = (like: readonly Widget[], layout: readonly Widget[]): Widget[] =>
  [...layout].sort((one, other) => indexOf(like, widgetId(one)) - indexOf(like, widgetId(other)));

/** The outcome settings Decisions can have for a simulation with `outcomes` outcomes, all of them together first. */
export const outcomeSettings = (outcomes: number): (number | null)[] => [
  null,
  ...Array.from({ length: Math.min(outcomes, LIMITS.outcomes) }, (_, index) => index),
];

/** The widgets that can still be added. */
export function missingWidgets(layout: readonly Widget[], outcomes: number): Topic[] {
  return widgetKinds
    .flatMap((kind) => (kind === "decisions" ? outcomeSettings(outcomes) : [null]).map((outcome) => ({ kind, outcome })))
    .filter((one) => indexOf(layout, widgetId(one)) < 0);
}

/* Keeping */

const VERSION = 1;

/** A layout as it is kept. */
export const writeLayout = (layout: readonly Widget[]): StoredLayout => ({ version: VERSION, widgets: layout });

function readWidget(stored: unknown): Widget | null {
  if (typeof stored !== "object" || stored === null) return null;
  const { kind, size, outcome = null } = stored as Record<string, unknown>;
  if (typeof kind !== "string" || !Object.hasOwn(facts, kind)) return null;
  const isPosition = typeof outcome === "number" && Number.isInteger(outcome) && outcome >= 0 && outcome < LIMITS.outcomes;
  if (outcome !== null && !(kind === "decisions" && isPosition)) return null;
  const read = { kind: kind as WidgetKind, outcome: outcome as number | null };
  return sizesOf(read).includes(size as WidgetSize) ? { ...read, size: size as WidgetSize } : null;
}

/** The layout that was kept, without what this version cannot show. `null`, for the default, when nothing is left. */
export function readLayout(stored: StoredLayout | null): Widget[] | null {
  if (stored?.version !== VERSION) return null;
  const { widgets } = stored;
  const layout = widgets.reduce<Widget[]>((kept, entry) => {
    const read = readWidget(entry);
    return read ? addWidget(kept, read) : kept;
  }, []);
  // An empty dashboard can only have been stored on purpose.
  return layout.length > 0 || widgets.length === 0 ? layout : null;
}

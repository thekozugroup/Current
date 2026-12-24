import { context } from "nsh";

/** Class strings the controls share, so each state looks the same everywhere.
 *
 * Type uses Tailwind's steps, whose sizes `theme.json` sets: `text-xs` 11/14 meta and section headers,
 * `text-sm` 13/16 body, rows and controls (`leading-5` for long reading), `text-base` 15/20 section titles,
 * `text-lg` 17/22 page titles, `text-2xl` 26/32 headline metrics with `tabular-nums`. Secondary text is
 * `captionText` 12/15, as the runtime takes no step of its own. Weights are 400, 500 and 600.
 */

/** Secondary text, 12/15: the facts under a name, the label beside a value. */
export const captionText = "text-(length:--text-caption) leading-(--leading-caption)";

/** The keyboard focus, drawn outside the control. */
export const focusRing = "focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring";
/** The keyboard focus of a row whose list clips what reaches past it. */
export const focusRingInside = "focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring";
/** How long a change takes. Each stands beside what it changes, and none lasts for people who asked for less motion. */
export const quick = "duration-[120ms] motion-reduce:transition-none";
/** For a part that moves within its control: the thumb of a switch, the arrow of a disclosure. */
export const turning = "duration-[180ms] motion-reduce:transition-none";
/** For what follows a run on its own, such as the marks of its rounds. */
export const steady = "duration-[240ms] motion-reduce:transition-none";
/** Hover and press washes. */
export const washTransition = `transition-colors ${quick}`;
/** The surface of every popup: menus, selects. */
export const popupSurface =
  `min-w-48 rounded-(--radius-card) border border-border bg-popover p-1 shadow-lg transition-opacity ${quick}`;
/**
 * What a popup fades in from, and a menu out to. A list of options has no fade out: its items cannot be taken
 * out of reach for the time it would take.
 */
export const popupHidden = "opacity-0";
const popupRowShape =
  "group flex-row items-center gap-2 rounded-(--radius-control) px-2 active:bg-primary-active disabled:opacity-40";
/**
 * A row inside a popup, `controlHeight()` high. Its corners sit concentric with the popup's. The pointer and the arrows move
 * the same focus, and the row that has it is filled with the accent, as in the menus of macOS.
 */
export const popupRow = `${popupRowShape} focus:bg-primary`;
/**
 * The same for a row of a menu. Return takes no row of one that was just opened with the pointer, so none is filled until
 * the pointer or a key is on it, also where the system gives the first one the focus.
 */
export const menuRow = `${popupRowShape} focus:hover:bg-primary focus-visible:bg-primary`;
/**
 * The row of an open submenu, which stays marked. Not by `aria-expanded:`, which goes before `focus:hover:` and would leave
 * the words white on this pale fill.
 */
export const openMenuRow = `${menuRow} bg-accent-active`;
/** The words and icons of a row of a menu while it is filled. */
export const menuInk = "group-focus:group-hover:text-primary-foreground group-focus-visible:text-primary-foreground";
/** The words and icons of a row inside a popup while it is the one Return takes. */
export const popupInk = "group-focus:text-primary-foreground";
/** The frame of a text field or a select, without its fill, which depends on the surface under it. */
export const fieldFrame =
  `rounded-(--radius-control) border border-input ${washTransition} disabled:opacity-40`;
/** The ring around a text field while it is edited, however the focus got there. */
const fieldFocus = "focus:outline-2 focus:outline-offset-1 focus:outline-ring";
const fieldFocusWithin = "focus-within:outline-2 focus-within:outline-offset-1 focus-within:outline-ring";
/** How a text field shows its focus and that something is wrong with it. A wrong one keeps its red line while it is edited. */
export const fieldState = (wrong: boolean): string =>
  `${fieldFocus} ${wrong ? "border-destructive" : "focus:border-ring"}`;
/** The same for a field made of several parts. */
export const fieldStateWithin = (wrong: boolean): string =>
  `${fieldFocusWithin} ${wrong ? "border-destructive" : "focus-within:border-ring"}`;

/** The widest a text to read through gets, as longer lines are hard to follow. */
export const readingWidth = "max-w-[640px]";
/** How a bar moves to its next length. */
export const slideTransition = `transition-transform ${steady}`;

/** What a control lies on: the page, or a sheet or dialog above it, whose fill leaves less room in the dark. */
export const Surface = context<"page" | "popover">("page");
/** The fill of a field on the surface the calling component is on. */
export const fieldFill = (): string => (Surface() === "popover" ? "bg-well" : "bg-card");
/** The fill of a secondary button on the surface the calling component is on. */
export const buttonFill = (): string =>
  Surface() === "popover"
    ? "bg-raised hover:bg-raised-hover active:bg-raised-active"
    : "bg-secondary hover:bg-secondary-hover active:bg-secondary-active";

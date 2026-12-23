/** Class strings the controls share, so each state looks the same everywhere.
 *
 * Type uses Tailwind's steps, whose sizes `theme.json` sets: `text-xs` 11/14 meta and section headers,
 * `text-sm` 13/16 body, rows and controls (`leading-5` for long reading), `text-base` 15/20 section titles,
 * `text-lg` 17/22 page titles, `text-2xl` 26/32 headline metrics with `tabular-nums`. Secondary text is
 * `text-[12px] leading-[15px]`. Weights are 400, 500 and 600.
 */

/** The keyboard focus, drawn outside the control. */
export const focusRing = "focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring";
/** The keyboard focus of a row whose list clips what reaches past it. */
export const focusRingInside = "focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring";
/** Hover and press washes. */
export const washTransition = "transition-colors duration-[120ms] motion-reduce:transition-none";
/** The surface of every popup: menus, selects. */
export const popupSurface =
  "min-w-48 rounded-(--radius-card) border border-border bg-popover p-1 shadow-lg transition-opacity duration-[120ms] motion-reduce:transition-none";
export const popupHidden = "opacity-0";
/** A row inside a popup. Its corners sit concentric with the popup's. */
export const popupRow =
  "group h-7 flex-row items-center gap-2 rounded-(--radius-control) px-2 hover:bg-accent focus:bg-accent active:bg-accent-active disabled:opacity-40";
/** The frame of a text field or a select. */
export const fieldFrame =
  "rounded-(--radius-control) border border-input bg-card transition-colors duration-[120ms] motion-reduce:transition-none disabled:opacity-40";

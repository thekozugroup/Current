import { signal, untracked } from "nsh";
import type { Simulation } from "../../api/types";
import { createConflicts } from "./conflicts";
import { createDraft } from "./draft";
import { createEdits } from "./edits";
import { createEstimate } from "./estimate";
import { createModels } from "./models";
import { createProblems } from "./problems";
import { createSaving } from "./saving";
import { createSuggestions } from "./suggestions";

/** Where the reader was when saving a new draft moved it to its own page, which shows the same form. */
interface Place {
  id: string;
  scroll: number;
  advanced: boolean;
}
let left: Place | null = null;
/** The place the form of `id` was left at. It is good for one time. */
function takePlace(id: string | undefined): Place | null {
  const place = left?.id === id ? left : null;
  left = null;
  return place;
}

/**
 * The state of one setup form, a part for each thing it does. `showSaved` puts a newer version of the simulation in
 * the place of this form.
 */
export function createSetup(saved: Simulation | null, spaceId: string | null, showSaved: (theirs: Simulation) => void) {
  const place = takePlace(saved?.id);
  const advancedOpen = signal(place?.advanced ?? false);
  // The first save brings a draft to its own page, which then is what says so.
  const justSaved = signal(place !== null);

  const draft = createDraft(saved, spaceId);
  const problems = createProblems(draft.form, () => advancedOpen.set(true));
  const edits = createEdits(draft, problems, () => justSaved.set(false));
  const conflicts = createConflicts(draft, showSaved);
  const { busy, asCopy, save, run } = createSaving(draft, problems, conflicts);
  return {
    draft,
    problems,
    edits,
    estimate: createEstimate(draft, problems),
    conflicts,
    saving: {
      busy,
      asCopy,
      run,
      save: async (): Promise<boolean> => {
        const done = await save();
        justSaved.set(done);
        return done;
      },
      /** Whether the last thing that happened to the form was that it was saved. */
      isSaved: (): boolean => justSaved() && !draft.dirty(),
    },
    suggestions: createSuggestions(draft, edits, problems),
    models: createModels(draft, edits, problems),
    advanced: {
      isOpen: (): boolean => advancedOpen(),
      setOpen: (open: boolean): void => advancedOpen.set(open),
    },
    startScroll: place?.scroll ?? 0,
    /** Keeps the place in the form for the page that shows it next. */
    rememberPlace: (scroll: number): void => {
      const id = draft.id();
      if (id !== null) left = { id, scroll, advanced: untracked(advancedOpen) };
    },
  };
}

export type Setup = ReturnType<typeof createSetup>;
/** The parts of the state that a part of the form takes. */
export type Uses<Part extends keyof Setup> = Pick<Setup, Part>;

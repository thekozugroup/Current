import { batch, signal } from "nsh";
import { rowInPlace } from "../../ui";
import type { Draft } from "./draft";
import { addKey, errorKey, type FormValues, hasText, LISTS, type RowList, type Rows, undoKey } from "./form";
import { type Problems, ROW_INPUTS } from "./problems";

/** What was taken out of a list, to put back until the list changes again. */
interface Removal {
  /** What it was, as the list names it: "Outcome 2". */
  label: string;
  /** The place in the list it was at. */
  at: number;
  /** The whole list as it was, as taking a segment out also changes the shares of the others. */
  before: Partial<FormValues>;
  /** The input that takes the keyboard focus when it comes back. */
  returnsTo: string;
}

/** Every change a person makes to the form. Each drops what was said about what it changes. */
export function createEdits(draft: Draft, problems: Problems, onEdit: () => void) {
  const { form } = draft;
  const changed = (keys: string[]): void => {
    onEdit();
    problems.forget(keys);
  };

  const removals = signal<Partial<Record<RowList, Removal>>>({});
  const dropRemovals = (lists: string[]): void => {
    if (!lists.some((list) => list in removals())) return;
    removals.set(Object.fromEntries(Object.entries(removals()).filter(([list]) => !lists.includes(list))));
  };

  const patch = (next: Partial<FormValues>): void => {
    form.set({ ...form(), ...next });
    dropRemovals(Object.keys(next));
    changed("segments" in next ? [...Object.keys(next), "shares"] : Object.keys(next));
  };
  const editRow = <L extends RowList>(list: L, rowId: string, next: Partial<Rows[L]>): void => {
    const { of, as } = LISTS[list];
    form.set({ ...form(), ...as(of(form()).map((row) => (row.id === rowId ? { ...row, ...next } : row))) });
    dropRemovals([list]);
    changed([...Object.keys(next).map((input) => errorKey(list, rowId, input)), "shares"]);
  };
  /** The row added last, which takes the keyboard focus as it appears. */
  let added: string | null = null;

  /** Changes a list in a way `undoRemoval` can take back. */
  const removing = <L extends RowList>(list: L, removal: Omit<Removal, "before">, change: () => void): void => {
    const { of, as } = LISTS[list];
    const before = as(of(form()));
    batch(() => {
      change();
      removals.set({ ...removals(), [list]: { ...removal, before } });
    });
  };

  /** The first input of the row that is at a place of a list now, or of the last one, or the button that adds one. */
  const inputAt = (list: RowList, at: number): string => {
    const rows: { id: string }[] = LISTS[list].of(form());
    const row = rowInPlace(rows, at);
    return row ? errorKey(list, row.id, ROW_INPUTS[list][0]) : addKey(list);
  };

  return {
    patch,
    editRow,
    addRow: <L extends RowList>(list: L, row: Rows[L]): void => {
      const { of, as, add } = LISTS[list];
      added = row.id;
      patch(as(add(of(form()), row)));
    },
    /** Whether a row came just now. */
    isAdded: (rowId: string): boolean => added === rowId,
    /** Takes a row out. When that loses something written, `removal` tells so until the list changes again. */
    removeRow: <L extends RowList>(list: L, rowId: string, label: string): void => {
      const { of, as, remove } = LISTS[list];
      const rows = of(form());
      const at = rows.findIndex((row) => row.id === rowId);
      const row = rows[at];
      if (!row) return;
      const change = (): void => patch(as(remove(rows, rowId)));
      const written = hasText(row);
      if (written) removing(list, { label, at, returnsTo: errorKey(list, rowId, ROW_INPUTS[list][0]) }, change);
      else change();
      // The button that was pressed is gone.
      problems.focus(written ? undoKey(list) : inputAt(list, at));
    },
    removeNote: (factorId: string, label: string): void => {
      const { factors } = form();
      const at = factors.findIndex((factor) => factor.id === factorId);
      const change = (): void => editRow("factors", factorId, { note: null });
      const written = !!factors[at]?.note?.trim();
      const returnsTo = errorKey("factors", factorId, "note");
      if (written) removing("factors", { label, at: at + 1, returnsTo }, change);
      else change();
      problems.focus(written ? undoKey("factors") : errorKey("factors", factorId, "value"));
    },
    /** Gives the keyboard focus to the first row of a list, or to the button that adds one. */
    focusList: (list: RowList): void => problems.focus(inputAt(list, 0)),
    removal: (list: RowList): Pick<Removal, "label" | "at"> | undefined => removals()[list],
    undoRemoval: (list: RowList): void => {
      const removal = removals()[list];
      if (!removal) return;
      patch(removal.before);
      problems.focus(removal.returnsTo);
    },
    rename: (next: string): void => {
      draft.name.set(next);
      changed(["name"]);
    },
    chooseSpace: (next: { id: string } | { newName: string }): void => {
      batch(() => {
        if ("id" in next) draft.space.set(next.id);
        draft.newSpace.set("newName" in next ? next.newName : null);
      });
      changed(["space"]);
    },
  };
}

export type Edits = ReturnType<typeof createEdits>;

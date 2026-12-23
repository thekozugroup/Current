import { batch, signal } from "nsh";
import type { Draft } from "./draft";
import { errorKey, type FormValues, hasText, LISTS, type RowList, type Rows } from "./form";
import type { Problems } from "./problems";

/** What was taken out of a list, to put back until the list changes again. */
interface Removal {
  /** What it was, as the list names it: "Outcome 2". */
  label: string;
  /** The place in the list it was at. */
  at: number;
  /** The whole list as it was, as taking a segment out also changes the shares of the others. */
  before: Partial<FormValues>;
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
      if (hasText(row)) removing(list, { label, at }, change);
      else change();
    },
    removeNote: (factorId: string, label: string): void => {
      const { factors } = form();
      const at = factors.findIndex((factor) => factor.id === factorId);
      const change = (): void => editRow("factors", factorId, { note: null });
      if (factors[at]?.note?.trim()) removing("factors", { label, at: at + 1 }, change);
      else change();
    },
    removal: (list: RowList): Pick<Removal, "label" | "at"> | undefined => removals()[list],
    undoRemoval: (list: RowList): void => {
      const removal = removals()[list];
      if (removal) patch(removal.before);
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

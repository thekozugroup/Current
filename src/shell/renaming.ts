import { signal } from "nsh";

const renamed = signal<string | null>(null);

/** The space or simulation whose name is being changed in its sidebar row. */
export const renamingId = (): string | null => renamed();
/** Turns the name in a sidebar row into a field. */
export const startRenaming = (id: string): void => renamed.set(id);
export const stopRenaming = (): void => renamed.set(null);

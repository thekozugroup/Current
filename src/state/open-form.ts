import { signal } from "nsh";

/** What the menus can do with the setup form on screen. */
export interface OpenForm {
  /** Whether leaving it now would lose something. */
  unsaved: () => boolean;
  save: () => void;
  run: () => void;
}

const form = signal<OpenForm | null>(null);
export const openForm = (): OpenForm | null => form();

/** Offers a form's Save draft and Run to the menus, until the function it returns is called. */
export function offerForm(next: OpenForm): () => void {
  form.set(next);
  return () => {
    if (form() === next) form.set(null);
  };
}

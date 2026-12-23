import { batch, signal } from "nsh";
import { createNewest } from "../../state/answers";
import { fetchModels, providers } from "../../state/providers";
import { counted } from "../../ui";
import type { Draft } from "./draft";
import type { Edits } from "./edits";

/** What came of asking an endpoint for its models. */
interface Note {
  error: boolean;
  text: string;
  remoteText?: string | null;
}

/** The endpoint the form runs on, and the models it lists. */
export function createModels(draft: Draft, edits: Edits) {
  const newest = createNewest();
  const busy = signal(false);
  const note = signal<Note | null>(null);
  const settle = (next: Note | null): void =>
    batch(() => {
      busy.set(false);
      note.set(next);
    });
  return {
    busy: (): boolean => busy(),
    note: (): Note | null => note(),
    load: async (): Promise<void> => {
      const chosen = draft.provider();
      if (!chosen) return;
      batch(() => {
        busy.set(true);
        note.set(null);
      });
      await newest(
        () => fetchModels(chosen.id),
        ({ length }) =>
          settle({
            error: false,
            text: length === 0 ? "The endpoint lists no models. Type a name." : `${counted(length, "model", "models")} found.`,
          }),
        ({ message, remoteText }) => settle({ error: true, text: message, remoteText }),
      );
    },
    /** Chooses an endpoint with its default model. What another one answers from now on is of no use. */
    chooseProvider: (providerId: string): void => {
      newest.drop();
      settle(null);
      edits.patch({ providerId, model: providers().find((one) => one.id === providerId)?.defaultModel ?? "" });
    },
  };
}

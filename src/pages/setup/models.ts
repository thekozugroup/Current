import { batch, signal } from "nsh";
import { besideEdit, createEndpointTest } from "../../endpoints/testing";
import { foundText, WHICH_MODEL } from "../../endpoints/words";
import { createNewest } from "../../state/answers";
import { addEndpoint, editEndpoint, fetchModels, providers } from "../../state/providers";
import { type Draft, usualModel } from "./draft";
import type { Edits } from "./edits";
import type { Problems } from "./problems";

/** What came of asking an endpoint for its models. */
interface Note {
  error: boolean;
  text: string;
  remoteText?: string | null;
}

/** The endpoint the form runs on, and the models it lists. */
export function createModels(draft: Draft, edits: Edits, problems: Problems) {
  const newest = createNewest();
  const busy = signal(false);
  const note = signal<Note | null>(null);
  const settle = (next: Note | null): void =>
    batch(() => {
      busy.set(false);
      note.set(next);
    });
  const test = createEndpointTest("Now choose a model");
  /** Chooses an endpoint with its usual model. What another one answers from now on is of no use. */
  const chooseProvider = (providerId: string): void => {
    newest.drop();
    settle(null);
    test.forget();
    const chosen = providers().find((one) => one.id === providerId);
    edits.patch({ providerId, model: chosen ? usualModel(chosen) : "" });
  };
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
            text: foundText(length, !!(draft.form().model.trim() || chosen.defaultModel), WHICH_MODEL),
          }),
        ({ message, remoteText, reason }) =>
          settle({ error: true, text: besideEdit({ message, reason }), remoteText }),
      );
    },
    testing: test.running,
    /** What a test of the chosen endpoint came to. */
    tested: test.result,
    /** Tests the chosen endpoint with the model chosen here. */
    test: async (): Promise<void> => {
      const chosen = draft.provider();
      if (chosen) await test.run({ id: chosen.id, model: draft.form().model.trim() || undefined });
    },
    /** Opens the chosen endpoint over the form. A model that was its default follows that. */
    edit: (): void => {
      const chosen = draft.provider();
      if (!chosen) return;
      editEndpoint(chosen, ({ defaultModel }) => {
        test.forget();
        if (draft.form().model === chosen.defaultModel) edits.patch({ model: defaultModel });
      });
    },
    chooseModel: (model: string): void => {
      test.forget();
      edits.patch({ model });
    },
    chooseProvider,
    /** Adds an endpoint and chooses it. The buttons that do this are gone once there is one, so the choice takes the focus. */
    addProvider: (): void =>
      addEndpoint(({ id }) => {
        chooseProvider(id);
        problems.focus("providerId");
      }),
  };
}

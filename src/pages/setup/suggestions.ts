import { batch, computed, signal } from "nsh";
import { type ApiError, request } from "../../api/client";
import { createNewest } from "../../state/answers";
import { providers } from "../../state/providers";
import type { Draft } from "./draft";
import type { Edits } from "./edits";
import { hasText, type SegmentRow } from "./form";
import type { Problems } from "./problems";

/** The button that brings the segments from before a suggestion back, as the form's focus knows it. */
export const UNDO_SUGGESTIONS = "suggestions.undo";

/** Segments that the chosen model suggests for the question. */
export function createSuggestions(draft: Draft, edits: Edits, problems: Problems) {
  const newest = createNewest();
  const busy = signal(false);
  const error = signal<ApiError | null>(null);
  /** The segments a suggestion took the place of, to bring back. */
  const replaced = signal<SegmentRow[] | null>(null);
  /** Segments that came after the person had gone on writing their own, for them to decide about. */
  const offered = signal<SegmentRow[] | null>(null);

  /** What is missing to suggest segments, and the input it belongs in. */
  const missing = computed<{ input: string; message: string } | null>(() => {
    const provider = draft.provider();
    if (!draft.form().question.trim()) return { input: "question", message: "Write the question first." };
    if (!provider) {
      const message = providers().length > 0 ? "Choose an endpoint under Model." : "Add an endpoint first.";
      return { input: "providerId", message };
    }
    if (!draft.form().model.trim() && !provider.defaultModel) {
      return { input: "model", message: "Choose a model under Model." };
    }
    return null;
  });
  /** What a press on Suggest segments found missing. */
  const foundMissing = signal<string | null>(null);
  /** What is still missing to suggest segments, once that was asked for. */
  const needed = () => (foundMissing() === missing()?.message ? missing() : null);

  const hasReplaced = (): boolean => replaced() !== null;
  const use = (segments: SegmentRow[]): void => {
    const before = draft.form().segments;
    batch(() => {
      edits.patch({ segments });
      offered.set(null);
      replaced.set(before.some(hasText) ? before : null);
    });
  };

  return {
    busy: (): boolean => busy(),
    error: (): ApiError | null => error(),
    /** What to do first. */
    problem: (): string | null => needed()?.message ?? null,
    /** Says at the input that has the focus now why it has it, as the button that sent it there may be out of view. */
    hint: (key: string): string | undefined =>
      needed()?.input === key ? "Needed to suggest segments." : undefined,
    ask: async (): Promise<void> => {
      const { question, context, providerId, model, segments: before } = draft.form();
      const gap = missing();
      foundMissing.set(gap?.message ?? null);
      if (gap !== null) problems.showInput(gap.input);
      if (gap !== null || !providerId) return;
      batch(() => {
        busy.set(true);
        error.set(null);
        replaced.set(null);
        offered.set(null);
      });
      await newest(
        () => request("population/suggest", { question, context, providerId, model }),
        ({ segments }) =>
          batch(() => {
            busy.set(false);
            // Every edit makes a new list, so the same one is untouched since.
            if (draft.form().segments === before) use(segments);
            else offered.set(segments);
          }),
        (failure) =>
          batch(() => {
            busy.set(false);
            // What one endpoint refused says nothing about the one chosen since.
            if (draft.form().providerId === providerId) error.set(failure);
          }),
      );
    },
    hasReplaced,
    undo: (): void => {
      const before = replaced();
      if (before) edits.patch({ segments: before });
      replaced.set(null);
      edits.focusList("segments");
    },
    hasOffered: (): boolean => offered() !== null,
    /** Settles what was offered: the suggestions take the place of the person's segments, or go. */
    settle: (choice: "use" | "keep"): void => {
      const segments = offered();
      if (choice === "use" && segments) use(segments);
      offered.set(null);
      // The button that was pressed is gone.
      if (hasReplaced()) problems.focus(UNDO_SUGGESTIONS);
      else edits.focusList("segments");
    },
  };
}

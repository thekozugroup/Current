import { batch, signal } from "nsh";
import { normalizeError, request } from "../../api/client";
import { LIMITS } from "../../api/limits";
import type { SimulationConfig } from "../../api/types";
import { createSpace, refreshLibrary, reportError } from "../../state/library";
import { lastEndpoint } from "../../state/preferences";
import { navigate } from "../../state/router";
import type { Conflicts, WayOn } from "./conflicts";
import type { Draft } from "./draft";
import { errorsFrom, type FormErrors, nameFrom } from "./form";
import type { Problems } from "./problems";

/** What a copy is called, as the core calls its own. A long name gives way to the ending. */
const copyOf = (name: string): string => `${name.slice(0, LIMITS.simulationName - 10)} copy`;

/** Saves the form and runs it. */
export function createSaving(draft: Draft, problems: Problems, conflicts: Conflicts) {
  const busy = signal<"save" | "run" | null>(null);

  /** Shows what went wrong with a request: at the inputs it names, else over the foot of the window. */
  const showFailure = (reason: unknown, sent: SimulationConfig): void => {
    const failure = normalizeError(reason);
    if (failure.fields.length > 0) problems.show(errorsFrom(failure.fields, sent));
    else reportError(failure);
  };

  const spaceProblem = (): FormErrors => {
    const named = draft.newSpace();
    if (named !== null) return named.trim() ? {} : { space: "Name the new space." };
    return draft.space() === null ? { space: "Choose a space." } : {};
  };
  /** The space to save in, made first when it is a new one. `null` when there is none, which is shown. */
  const spaceToUse = async (): Promise<string | null> => {
    const problem = spaceProblem();
    if ("space" in problem) {
      problems.show(problem);
      return null;
    }
    const named = draft.newSpace();
    if (named === null) return draft.space();
    const made = await createSpace(named.trim());
    if (!made) return null;
    batch(() => {
      draft.space.set(made.id);
      draft.newSpace.set(null);
    });
    return made.id;
  };

  /**
   * Creates or updates the simulation with the setup `sent`: `over` whatever is there by now, or as a `copy`.
   * Resolves with its id, or `null` with the problems shown.
   */
  const persist = async (sent: SimulationConfig, how: Exclude<WayOn, null> = "again"): Promise<string | null> => {
    const spaceId = await spaceToUse();
    if (spaceId === null) return null;
    const copied = how === "copy";
    const called = draft.name().trim() || nameFrom(sent.question);
    const name = copied ? copyOf(called) : called;
    const id = copied ? null : draft.id();
    const unchanged = how === "again" && draft.isSaved(sent);
    try {
      const answer =
        id === null
          ? await request("simulations/create", { spaceId, name, config: sent })
          : await request("simulations/update", {
              id,
              spaceId,
              name,
              ...(unchanged ? {} : { config: sent }),
              ...(how === "over" ? {} : { expectedRevision: draft.stored()?.revision }),
            });
      batch(() => {
        draft.keep(answer, sent, copied || !!draft.name().trim());
        problems.clear();
      });
      if (sent.providerId) lastEndpoint.set(sent.providerId);
      await refreshLibrary();
      return answer.id;
    } catch (reason) {
      try {
        const next = await conflicts.after(reason, sent);
        return next === null ? null : await persist(sent, next);
      } catch (failure) {
        showFailure(failure, sent);
        return null;
      }
    }
  };

  /** What keeps the setup from running, by input. The core answers for the setup and the form for the space. */
  const problemsOf = async (config: SimulationConfig): Promise<FormErrors> => {
    try {
      const { problems: found } = await request("simulations/estimate", { id: draft.id(), config });
      return { ...spaceProblem(), ...errorsFrom(found, config) };
    } catch (reason) {
      // A check that failed for another reason stops nothing: starting the run checks the same again.
      return { ...spaceProblem(), ...errorsFrom(normalizeError(reason).fields, config) };
    }
  };

  /** Starts the simulation `id` with the setup `sent`. Resolves with the id of the one that runs, or `null`. */
  const start = async (id: string, sent: SimulationConfig): Promise<string | null> => {
    try {
      await request("simulations/run", { id, expectedRevision: draft.stored()?.revision });
      return id;
    } catch (reason) {
      const next = await conflicts.after(reason, sent);
      if (next === null) return null;
      const kept = next === "again" ? id : await persist(sent, next);
      return kept === null ? null : start(kept, sent);
    }
  };

  return {
    busy: (): "save" | "run" | null => busy(),
    /** Saves the form as a draft. Resolves with whether it did. */
    save: async (): Promise<boolean> => {
      if (busy() !== null) return false;
      busy.set("save");
      const id = await persist(draft.config());
      busy.set(null);
      return id !== null;
    },
    /** Checks the setup, saves it, starts the run and shows its Overview. A setup that cannot run leaves no draft. */
    run: async (): Promise<void> => {
      if (busy() !== null) return;
      const sent = draft.config();
      busy.set("run");
      try {
        const found = await problemsOf(sent);
        if (Object.keys(found).length > 0) {
          problems.show(found);
          return;
        }
        const kept = await persist(sent);
        const started = kept === null ? null : await start(kept, sent);
        if (started === null) return;
        await refreshLibrary();
        navigate({ page: "simulation", simulationId: started, tab: "overview" });
      } catch (reason) {
        showFailure(reason, sent);
      } finally {
        busy.set(null);
      }
    },
  };
}

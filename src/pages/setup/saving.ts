import { batch, signal } from "nsh";
import { normalizeError, request } from "../../api/client";
import type { Simulation, SimulationConfig } from "../../api/types";
import { askFor } from "../../state/arrival";
import { createSpace, refreshLibrary, reportError, simulations } from "../../state/library";
import { lastEndpoint, lastModels } from "../../state/preferences";
import { navigate } from "../../state/router";
import type { Conflicts, WayOn } from "./conflicts";
import type { Draft } from "./draft";
import { errorsFrom, type FormErrors, nameFrom } from "./form";
import type { Problems } from "./problems";

/** Copies the simulation `id` with another setup. Without a `name` the core gives the copy one. */
async function saveCopy(id: string, spaceId: string, name: string | undefined, config: SimulationConfig): Promise<Simulation> {
  const copy = await request("simulations/duplicate", { id, spaceId, name });
  try {
    return await request("simulations/update", { id: copy.id, config });
  } catch (reason) {
    // A copy without what was typed is of no use. Why it could not be saved is what counts.
    await request("simulations/delete", { id: copy.id }).catch(() => undefined);
    throw reason;
  }
}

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
    const id = draft.id();
    const copied = how === "copy" && id !== null;
    const typed = draft.name().trim();
    const name = typed || nameFrom(sent.question);
    const unchanged = how === "again" && draft.isSaved(sent);
    try {
      const answer = copied
        ? await saveCopy(id, spaceId, typed && typed !== draft.stored()?.name ? typed : undefined, sent)
        : id === null
          ? await request("simulations/create", { spaceId, name, config: sent })
          : await request("simulations/update", {
              id,
              spaceId,
              name,
              ...(unchanged ? {} : { config: sent }),
              ...(how === "over" ? {} : { expectedRevision: draft.stored()?.revision }),
            });
      batch(() => {
        draft.keep(answer, sent, copied || !!typed);
        problems.clear();
      });
      if (sent.providerId) {
        lastEndpoint.set(sent.providerId);
        if (sent.model) lastModels.set({ ...lastModels.get(), [sent.providerId]: sent.model });
      }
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

  /** Whether the setup can only be saved beside its simulation, as a run elsewhere has fixed that one since. */
  const asCopy = (): boolean => {
    const id = draft.id();
    const status = simulations().find((one) => one.id === id)?.status;
    return status === "running" || status === "completed";
  };

  return {
    busy: (): "save" | "run" | null => busy(),
    asCopy,
    /** Saves the form as a draft, in a copy where it has to. Resolves with whether it did. */
    save: async (): Promise<boolean> => {
      if (busy() !== null) return false;
      busy.set("save");
      const id = await persist(draft.config(), asCopy() ? "copy" : "again");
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
        askFor("page", started);
        navigate({ page: "simulation", simulationId: started, tab: "overview" });
      } catch (reason) {
        showFailure(reason, sent);
      } finally {
        busy.set(null);
      }
    },
  };
}

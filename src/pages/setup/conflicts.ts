import { cleanup, signal } from "nsh";
import { normalizeError, request } from "../../api/client";
import type { Simulation, SimulationConfig } from "../../api/types";
import { type Draft, holdsResults } from "./draft";
import { sameSetup } from "./form";

/** What to do about a change someone else saved: save the form over it, show it instead, or neither. */
export type ConflictChoice = "mine" | "theirs" | "cancel";

/** A change made elsewhere that is in the way. */
export interface Conflict {
  /**
   * What happened to the simulation. A run that goes on or finished has `fixed` its setup, so what is here can only
   * go in a copy.
   */
  change: "edited" | "ran" | "fixed";
  /** Whether saving over it deletes what a run collected. */
  deletes: boolean;
}

/** How to go on after a refusal: as before, over the other change, or beside it. `null` stops. */
export type WayOn = "again" | "over" | "copy" | null;

type Version = Pick<Simulation, "name" | "status" | "startedAt" | "config">;
type Theirs = Version & Pick<Simulation, "headline" | "usage">;

/** What happened to `known` elsewhere, or `null` when nothing the form shows changed. `sent` is what is to be saved. */
export function conflictBetween(known: Version, theirs: Theirs, sent: SimulationConfig): Conflict | null {
  // Each start of a run raises the revision too.
  const ran = theirs.status !== "draft" && (theirs.status !== known.status || theirs.startedAt !== known.startedAt);
  const same = theirs.name === known.name && sameSetup(theirs.config, known.config);
  if (same && !ran) return null;
  if (theirs.status === "completed" || theirs.status === "running") return { change: "fixed", deletes: false };
  const deletes = holdsResults(theirs) && (ran || !sameSetup(sent, theirs.config));
  return { change: ran ? "ran" : "edited", deletes };
}

/**
 * Changes someone else made while the form was open, which wait for the person to choose. `showSaved` puts the
 * other version in the place of this form.
 */
export function createConflicts(draft: Draft, showSaved: (theirs: Simulation) => void) {
  const waiting = signal<(Conflict & { answer: (choice: ConflictChoice) => void }) | null>(null);
  const settle = (choice: ConflictChoice): void => {
    const now = waiting();
    waiting.set(null);
    now?.answer(choice);
  };
  cleanup(() => settle("cancel"));

  return {
    now: (): Conflict | null => waiting(),
    settle,
    /**
     * Deals with a refusal, because of a change made elsewhere, to save or run the setup `sent`. Any other failure
     * is thrown again.
     */
    after: async (reason: unknown, sent: SimulationConfig): Promise<WayOn> => {
      const known = draft.stored();
      if (known === null || normalizeError(reason).code !== "conflict") throw reason;
      const theirs = await request("simulations/get", { id: known.id });
      if (theirs.revision === known.revision) throw reason;
      const conflict = conflictBetween(known, theirs, sent);
      if (conflict === null) {
        draft.catchUp(theirs);
        return "again";
      }
      const choice = await new Promise<ConflictChoice>((answer) => waiting.set({ ...conflict, answer }));
      if (choice === "mine") return conflict.change === "fixed" ? "copy" : "over";
      if (choice === "theirs") {
        draft.letGo();
        showSaved(theirs);
      }
      return null;
    },
  };
}

export type Conflicts = ReturnType<typeof createConflicts>;

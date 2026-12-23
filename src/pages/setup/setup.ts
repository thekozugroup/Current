import { batch, cleanup, computed, effect, signal, untracked, type ViewRef } from "nsh";
import { type ApiError, normalizeError, request } from "../../api/client";
import type { Estimate, Simulation, SimulationConfig } from "../../api/types";
import { createSpace, refreshLibrary, reportError, simulations, spaces } from "../../state/library";
import { lastEndpoint } from "../../state/preferences";
import { fetchModels, providers } from "../../state/providers";
import { navigate } from "../../state/router";
import { counted, type Focusable } from "../../ui";
import {
  blankForm,
  configFrom,
  errorKey,
  errorsFrom,
  formFrom,
  hasText,
  nameFrom,
  sameSetup,
  type EventRow,
  type FactorRow,
  type FormErrors,
  type FormValues,
  type OutcomeRow,
  type SegmentRow,
  withoutSegment,
  withSegment,
} from "./form";

interface Rows {
  factors: FactorRow;
  segments: SegmentRow;
  outcomes: OutcomeRow;
  events: EventRow;
}
export type RowList = keyof Rows;

/** What was taken out of a list, to put back until the list changes again. */
interface Removal {
  /** What it was, as the list names it: "Outcome 2". */
  label: string;
  /** The place in the list it was at. */
  at: number;
  /** The whole list as it was, as taking a segment out also changes the shares of the others. */
  before: Rows[RowList][];
}

/** How long the form rests after a change before the estimate is asked for again, in milliseconds. */
const ESTIMATE_DELAY = 400;

/** Where the reader was when saving a new draft moved it to its own page, which shows the same form. */
let resumeAt: { id: string; scroll: number; advanced: boolean } | null = null;

/** The space a new simulation starts in when none was asked for: the one used last. */
const usualSpace = (): string | null => simulations()[0]?.spaceId ?? spaces().at(-1)?.id ?? null;

/** A row's inputs from first to last, for the first one with a problem. */
const ROW_INPUTS: Record<RowList, string[]> = {
  factors: ["name", "value", "note"],
  segments: ["name", "share", "description"],
  outcomes: ["prompt", "options", "scaleMin", "minLabel", "scaleMax", "maxLabel"],
  events: ["round", "content"],
};

/** Inputs that Advanced hides while it is closed. */
const ADVANCED = ["activeShare", "temperature", "concurrency", "seed"];

/** Inputs of the form alone, which the core's check of a setup says nothing about. */
const OWN_CHECKS = ["space", "name"];

/** What to do about a change someone else saved: save the form over it, show it instead, or neither. */
export type ConflictChoice = "mine" | "theirs" | "cancel";

/** A change made elsewhere that is in the way. */
export interface Conflict {
  /** What happened to the simulation. A run that `finished` fixes its setup, so what is here can only go in a copy. */
  change: "edited" | "ran" | "finished";
  /** Whether saving over it deletes what a run collected. */
  deletes: boolean;
  answer: (choice: ConflictChoice) => void;
}

/**
 * The state of one setup form: what it holds, what is wrong with it, what it costs, and saving and running it.
 * `showSaved` puts a newer version of the simulation in the place of this form.
 */
export function createSetup(saved: Simulation | null, spaceId: string | null, showSaved: (theirs: Simulation) => void) {
  const form = signal<FormValues>(saved ? formFrom(saved.config) : blankForm());
  const name = signal(saved?.name ?? "");
  const space = signal<string | null>(saved?.spaceId ?? spaceId ?? usualSpace());
  /** The name of a space to create with the simulation, or `null` to use `space`. */
  const newSpace = signal<string | null>(!saved && spaces().length === 0 ? "My simulations" : null);
  const id = signal<string | null>(saved?.id ?? null);
  const errors = signal<FormErrors>({});
  /** What the core says about values as they are typed, such as a number out of range. */
  const liveErrors = signal<FormErrors>({});
  const estimate = signal<Estimate | null>(null);
  /** The core could not work the last estimate out, though no input is wrong. */
  const estimateFailed = signal(false);
  const busy = signal<"save" | "run" | null>(null);
  const resumed = saved && resumeAt?.id === saved.id ? resumeAt : null;
  // The first save brings a draft to its own page, which then is what says so.
  const justSaved = signal(resumed !== null);
  resumeAt = null;
  const advancedOpen = signal(resumed?.advanced ?? false);

  if (!saved) {
    const usual = providers().find((one) => one.id === lastEndpoint.get()) ?? providers()[0];
    if (usual) form.set({ ...form(), providerId: usual.id, model: usual.defaultModel });
  }

  const config = computed(() => configFrom(form()));
  const configText = computed(() => JSON.stringify(config()));
  const content = computed(() => JSON.stringify([space(), newSpace(), name(), configText()]));
  const savedContent = signal(untracked(content));
  /** The setup as the core has it. */
  let savedConfig: SimulationConfig | null = saved ? untracked(config) : null;
  /** The simulation as the core answered last. Its revision tells whether someone else changed it since. */
  let stored: Simulation | null = saved;
  const dirty = computed(() => content() !== savedContent());

  const provider = computed(() => providers().find((one) => one.id === form().providerId) ?? null);
  const hasResults = saved !== null && (saved.status === "failed" || saved.status === "cancelled");
  /** The name a simulation nobody named was given, which follows its question while the form is open. */
  let givenName: string | null = null;
  /** Whether saving now deletes what the last run collected. */
  let discards = hasResults;
  const discardsResults = (): boolean => discards && savedConfig !== null && !sameSetup(config(), savedConfig);

  // Errors and their inputs

  const anchors = new Map<string, ViewRef>();
  const inputs = new Map<string, Focusable>();
  const error = (key: string): string | undefined => errors()[key] ?? liveErrors()[key];
  const forget = (keys: string[]): void => {
    justSaved.set(false);
    if (keys.some((key) => key in errors())) {
      errors.set(Object.fromEntries(Object.entries(errors()).filter(([key]) => !keys.includes(key))));
    }
  };
  const allErrors = (): FormErrors => ({ ...liveErrors(), ...errors() });
  /** The form's inputs from top to bottom. */
  const inOrder = (): string[] => {
    const rows = (list: RowList) =>
      form()[list].flatMap((row) => ROW_INPUTS[list].map((input) => errorKey(list, row.id, input)));
    return [
      "space",
      "name",
      "question",
      "context",
      ...rows("factors"),
      "size",
      ...rows("segments"),
      "shares",
      "proposition",
      ...rows("outcomes"),
      "rounds",
      ...rows("events"),
      "providerId",
      "model",
      ...ADVANCED,
    ];
  };
  const openAdvancedFor = (problems: FormErrors): void => {
    if (ADVANCED.some((key) => key in problems)) advancedOpen.set(true);
  };
  /** Scrolls to an input and gives it the keyboard focus. */
  const showInput = (key: string): void => {
    // Once the messages are laid out, as they push the inputs down.
    setTimeout(() => {
      // A row's inputs share the anchor of their row, `list.id`.
      const anchor = anchors.get(key) ?? anchors.get(key.split(".").slice(0, 2).join("."));
      inputs.get(key)?.focus();
      anchor?.reveal({ vertical: "center" });
    }, 0);
  };
  /** Shows the first input with a problem. */
  const showFirstProblem = (): void => {
    const problems = allErrors();
    openAdvancedFor(problems);
    const first = inOrder().find((key) => key in problems) ?? Object.keys(problems)[0];
    if (first !== undefined) showInput(first);
  };
  const showErrors = (next: FormErrors): void => {
    errors.set(next);
    showFirstProblem();
  };
  /** Brings the problems on screen up to date after an edit. New ones wait for the next press on Run. */
  const refreshErrors = (now: FormErrors): void => {
    const still = Object.entries(errors()).flatMap(([key, message]) =>
      OWN_CHECKS.includes(key) ? [[key, message]] : key in now ? [[key, now[key]!]] : [],
    );
    errors.set(Object.fromEntries(still));
  };
  /** Shows what went wrong with a request: at the inputs it names, else over the foot of the window. */
  const showFailure = (reason: unknown, sent: SimulationConfig): void => {
    const failure: ApiError = normalizeError(reason);
    if (failure.fields.length > 0) showErrors(errorsFrom(failure.fields, sent));
    else reportError(failure);
  };

  // Editing

  const removals = signal<Partial<Record<RowList, Removal>>>({});
  const keepRemovals = (changed: string[]): void => {
    if (!changed.some((list) => list in removals())) return;
    removals.set(Object.fromEntries(Object.entries(removals()).filter(([list]) => !changed.includes(list))));
  };

  const patch = (next: Partial<FormValues>): void => {
    form.set({ ...form(), ...next });
    keepRemovals(Object.keys(next));
    forget("segments" in next ? [...Object.keys(next), "shares"] : Object.keys(next));
  };
  const editRow = <L extends RowList>(list: L, rowId: string, next: Partial<Rows[L]>): void => {
    const rows = form()[list] as Rows[L][];
    form.set({ ...form(), [list]: rows.map((row) => (row.id === rowId ? { ...row, ...next } : row)) });
    keepRemovals([list]);
    forget([...Object.keys(next).map((input) => errorKey(list, rowId, input)), "shares"]);
  };
  /** The row added last, which takes the keyboard focus as it appears. */
  let added: string | null = null;
  const addRow = <L extends RowList>(list: L, row: Rows[L]): void => {
    added = row.id;
    if (list === "segments") {
      patch({ segments: withSegment(form().segments, row as SegmentRow) });
      return;
    }
    patch({ [list]: [...(form()[list] as Rows[L][]), row] } as Partial<FormValues>);
  };
  /** Changes a list in a way `undoRemoval` can take back. */
  const removing = <L extends RowList>(list: L, removal: Omit<Removal, "before">, change: () => void): void => {
    const before = form()[list];
    batch(() => {
      change();
      removals.set({ ...removals(), [list]: { ...removal, before } });
    });
  };
  const removeRow = (list: RowList, rowId: string, label: string): void => {
    const rows = form()[list] as Rows[RowList][];
    const at = rows.findIndex((row) => row.id === rowId);
    const row = rows[at];
    if (!row) return;
    const change = (): void =>
      list === "segments"
        ? patch({ segments: withoutSegment(form().segments, rowId) })
        : patch({ [list]: rows.filter((one) => one.id !== rowId) } as Partial<FormValues>);
    if (hasText(row)) removing(list, { label, at }, change);
    else change();
  };
  const removeNote = (factorId: string, label: string): void => {
    const at = form().factors.findIndex((factor) => factor.id === factorId);
    const change = (): void => editRow("factors", factorId, { note: null });
    if (form().factors[at]?.note?.trim()) removing("factors", { label, at: at + 1 }, change);
    else change();
  };
  const undoRemoval = (list: RowList): void => {
    const removal = removals()[list];
    if (removal) patch({ [list]: removal.before } as Partial<FormValues>);
  };

  // The estimate

  let estimates = 0;
  effect(() => {
    const sent = JSON.parse(configText()) as SimulationConfig;
    const simulation = id();
    const wait = setTimeout(() => {
      const number = ++estimates;
      request("simulations/estimate", { id: simulation, config: sent })
        .then((next) => {
          if (number !== estimates) return;
          batch(() => {
            estimate.set(next);
            estimateFailed.set(false);
            liveErrors.set({});
            refreshErrors(errorsFrom(next.problems, sent));
          });
        })
        .catch((reason: unknown) => {
          if (number !== estimates) return;
          const problems = errorsFrom(normalizeError(reason).fields, sent);
          batch(() => {
            estimate.set(null);
            estimateFailed.set(Object.keys(problems).length === 0);
            liveErrors.set(problems);
            openAdvancedFor(problems);
          });
        });
    }, ESTIMATE_DELAY);
    return () => clearTimeout(wait);
  });
  cleanup(() => (estimates = -1));

  // A name or a space given in the sidebar meanwhile. What was typed here stays.
  effect(() => {
    const listed = simulations().find((one) => one.id === id());
    if (!listed) return;
    queueMicrotask(() => {
      const [spaceWas, newWas, nameWas, setupWas] = JSON.parse(savedContent()) as [string, string | null, string, string];
      const renamed = listed.name !== (givenName ?? nameWas);
      if (!renamed && listed.spaceId === spaceWas) return;
      const nameNow = renamed ? listed.name : nameWas;
      if (renamed) givenName = null;
      batch(() => {
        if (name() === nameWas) name.set(nameNow);
        if (space() === spaceWas) space.set(listed.spaceId);
        savedContent.set(JSON.stringify([listed.spaceId, newWas, nameNow, setupWas]));
      });
      if (stored) stored = { ...stored, name: listed.name, spaceId: listed.spaceId };
    });
  });

  // Saving and running

  /** Waits for the person to choose, while someone else's change is in the way. */
  const conflict = signal<Conflict | null>(null);
  const settleConflict = (choice: ConflictChoice): void => {
    const now = conflict();
    conflict.set(null);
    now?.answer(choice);
  };
  cleanup(() => settleConflict("cancel"));

  /**
   * Deals with a refusal, because of a change made elsewhere, to save or run the setup `sent`. Resolves with how
   * to go on: `again` when nothing the form shows was changed, `over` to save over the change, `copy` to save
   * beside it, or `null` to stop. Any other failure is thrown.
   */
  const afterConflict = async (reason: unknown, sent: SimulationConfig): Promise<"again" | "over" | "copy" | null> => {
    const known = stored;
    if (known === null || normalizeError(reason).code !== "conflict") throw reason;
    const theirs = await request("simulations/get", { id: known.id });
    if (theirs.revision === known.revision) throw reason;
    // Each start of a run raises the revision too. Of one that is going the core says so itself.
    const ran = theirs.status !== "draft" && (theirs.status !== known.status || theirs.startedAt !== known.startedAt);
    const same = theirs.name === known.name && sameSetup(theirs.config, known.config);
    if (theirs.status === "running" || (same && !ran)) {
      stored = theirs;
      return "again";
    }
    const finished = theirs.status === "completed";
    const change = finished ? "finished" : ran ? "ran" : "edited";
    const deletes = !finished && theirs.status !== "draft" && (ran || !sameSetup(sent, theirs.config));
    const choice = await new Promise<ConflictChoice>((answer) => conflict.set({ change, deletes, answer }));
    if (choice === "mine") return finished ? "copy" : "over";
    if (choice === "theirs") {
      // Nothing here is to be kept, so leaving this form asks nothing.
      savedContent.set(content());
      showSaved(theirs);
    }
    return null;
  };

  const spaceProblem = (): FormErrors => {
    if (newSpace() !== null) return newSpace()!.trim() ? {} : { space: "Name the new space." };
    return space() === null ? { space: "Choose a space." } : {};
  };

  /**
   * Creates or updates the simulation with the setup `sent`: `over` whatever is there by now, or as a `copy`.
   * Resolves with its id, or `null` with the problems shown.
   */
  const persist = async (sent: SimulationConfig, how: "checked" | "over" | "copy" = "checked"): Promise<string | null> => {
    const problem = spaceProblem();
    if ("space" in problem) {
      showErrors(problem);
      return null;
    }
    if (newSpace() !== null) {
      const made = await createSpace(newSpace()!.trim());
      if (!made) return null;
      batch(() => {
        space.set(made.id);
        newSpace.set(null);
      });
    }
    const spaceNow = space()!;
    const copied = how === "copy";
    const called = name().trim() || nameFrom(sent.question);
    const nameNow = copied ? `${called.slice(0, 110)} copy` : called;
    const now = copied ? null : id();
    const unchanged = how === "checked" && savedConfig !== null && sameSetup(sent, savedConfig);
    try {
      const answer =
        now === null
          ? await request("simulations/create", { spaceId: spaceNow, name: nameNow, config: sent })
          : await request("simulations/update", {
              id: now,
              spaceId: spaceNow,
              name: nameNow,
              ...(unchanged ? {} : { config: sent }),
              ...(how === "over" ? {} : { expectedRevision: stored?.revision }),
            });
      if (!unchanged) discards = false;
      savedConfig = sent;
      stored = answer;
      const typedName = copied || name().trim() ? answer.name : "";
      givenName = typedName ? null : answer.name;
      batch(() => {
        id.set(answer.id);
        name.set(typedName);
        errors.set({});
        // What was typed while the request ran is not saved yet.
        savedContent.set(JSON.stringify([spaceNow, null, typedName, JSON.stringify(sent)]));
      });
      if (sent.providerId) lastEndpoint.set(sent.providerId);
      await refreshLibrary();
      return answer.id;
    } catch (reason) {
      try {
        const next = await afterConflict(reason, sent);
        if (next === null) return null;
        return await persist(sent, next === "again" ? "checked" : next);
      } catch (failure) {
        showFailure(failure, sent);
        return null;
      }
    }
  };

  const save = async (): Promise<boolean> => {
    if (busy() !== null) return false;
    busy.set("save");
    const savedId = await persist(config());
    batch(() => {
      busy.set(null);
      justSaved.set(savedId !== null);
    });
    return savedId !== null;
  };

  /** What keeps the setup from running, by input. The core answers for the setup and the form for the space. */
  const problemsOf = async (sent: SimulationConfig): Promise<FormErrors> => {
    try {
      const { problems } = await request("simulations/estimate", { id: id(), config: sent });
      return { ...spaceProblem(), ...errorsFrom(problems, sent) };
    } catch (reason) {
      // A check that failed for another reason stops nothing: starting the run checks the same again.
      return { ...spaceProblem(), ...errorsFrom(normalizeError(reason).fields, sent) };
    }
  };

  /** Starts the simulation `saved` with the setup `sent`. Resolves with the id of the one that runs, or `null`. */
  const start = async (saved: string, sent: SimulationConfig): Promise<string | null> => {
    try {
      await request("simulations/run", { id: saved, expectedRevision: stored?.revision });
      return saved;
    } catch (reason) {
      const next = await afterConflict(reason, sent);
      if (next === null) return null;
      const kept = next === "again" ? saved : await persist(sent, next);
      return kept === null ? null : start(kept, sent);
    }
  };

  /** Checks the setup, saves it, starts the run and shows its Overview. A setup that cannot run leaves no draft. */
  const run = async (): Promise<void> => {
    if (busy() !== null) return;
    const sent = config();
    busy.set("run");
    try {
      const problems = await problemsOf(sent);
      if (Object.keys(problems).length > 0) {
        showErrors(problems);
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
  };

  // Help from the chosen model

  const suggesting = signal(false);
  const suggestError = signal<ApiError | null>(null);
  /** The segments a suggestion took the place of, to bring back. */
  const replaced = signal<SegmentRow[] | null>(null);
  /** What is missing to suggest segments, and the input it belongs in. */
  const missing = computed<{ input: string; message: string } | null>(() => {
    if (!form().question.trim()) return { input: "question", message: "Write the question first." };
    if (!provider()) {
      const message = providers().length > 0 ? "Choose an endpoint under Model." : "Add an endpoint first.";
      return { input: "providerId", message };
    }
    if (!form().model.trim() && !provider()!.defaultModel) return { input: "model", message: "Choose a model under Model." };
    return null;
  });
  /** What a press on Suggest segments found missing. */
  const foundMissing = signal<string | null>(null);
  /** What is still missing to suggest segments, once that was asked for. */
  const neededToSuggest = () => (foundMissing() === missing()?.message ? missing() : null);
  const suggestSegments = async (): Promise<void> => {
    const { question, context, providerId, model, segments: before } = form();
    const gap = missing();
    foundMissing.set(gap?.message ?? null);
    if (gap !== null) showInput(gap.input);
    if (gap !== null || !providerId) return;
    batch(() => {
      suggesting.set(true);
      suggestError.set(null);
      replaced.set(null);
    });
    try {
      const { segments } = await request("population/suggest", { question, context, providerId, model });
      batch(() => {
        patch({ segments });
        if (before.some((segment) => segment.name.trim() || segment.description.trim())) replaced.set(before);
      });
    } catch (reason) {
      suggestError.set(normalizeError(reason));
    } finally {
      suggesting.set(false);
    }
  };

  const fetching = signal(false);
  const modelsNote = signal<{ error: boolean; text: string; remoteText?: string | null } | null>(null);
  const loadModels = async (): Promise<void> => {
    const chosen = provider();
    if (!chosen) return;
    batch(() => {
      fetching.set(true);
      modelsNote.set(null);
    });
    try {
      const found = await fetchModels(chosen.id);
      const text = `${counted(found.length, "model", "models")} found.`;
      modelsNote.set({ error: false, text: found.length === 0 ? "The endpoint lists no models. Type a name." : text });
    } catch (reason) {
      const { message, remoteText } = normalizeError(reason);
      modelsNote.set({ error: true, text: message, remoteText });
    } finally {
      fetching.set(false);
    }
  };
  const chooseProvider = (providerId: string): void => {
    modelsNote.set(null);
    patch({ providerId, model: providers().find((one) => one.id === providerId)?.defaultModel ?? "" });
  };

  return {
    form,
    name,
    space,
    newSpace,
    id,
    estimate,
    estimateFailed,
    busy,
    justSaved,
    advancedOpen,
    dirty,
    provider,
    hasResults: () => discards,
    discardsResults,
    startScroll: resumed?.scroll ?? 0,
    /** Keeps the place in the form for the page that shows it next. */
    rememberPlace: (scroll: number): void => {
      const now = id();
      if (now !== null) resumeAt = { id: now, scroll, advanced: advancedOpen() };
    },
    error,
    errorCount: () => Object.keys(allErrors()).length,
    showFirstProblem,
    /** Names the view to scroll to for the input or row `key`. */
    anchor: (key: string) => (view: ViewRef) => void anchors.set(key, view),
    /** Names the input that takes the keyboard focus when `key` has a problem. */
    input: (key: string) => (field: Focusable) => void inputs.set(key, field),
    rename: (next: string): void => {
      name.set(next);
      forget(["name"]);
    },
    chooseSpace: (next: { id: string } | { newName: string }): void => {
      batch(() => {
        if ("id" in next) space.set(next.id);
        newSpace.set("newName" in next ? next.newName : null);
      });
      forget(["space"]);
    },
    patch,
    editRow,
    addRow,
    isAdded: (rowId: string): boolean => added === rowId,
    removeRow,
    removeNote,
    removal: (list: RowList): Removal | undefined => removals()[list],
    undoRemoval,
    save,
    run,
    /** Whether someone else's change waits for the person to choose. */
    conflict: (): Conflict | null => conflict(),
    settleConflict,
    suggesting,
    suggestError,
    suggestProblem: (): string | null => neededToSuggest()?.message ?? null,
    /** Says at the input that has the focus now why it has it, as the button that sent it there may be out of view. */
    suggestHint: (key: string): string | undefined =>
      neededToSuggest()?.input === key ? "Needed to suggest segments." : undefined,
    suggestSegments,
    replaced,
    fetching,
    modelsNote,
    loadModels,
    chooseProvider,
  };
}

export type Setup = ReturnType<typeof createSetup>;

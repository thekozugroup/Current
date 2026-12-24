import { batch, computed, effect, signal, untracked } from "nsh";
import type { Provider, Simulation, SimulationConfig } from "../../api/types";
import { simulations, spaces } from "../../state/library";
import { lastEndpoint, lastModels } from "../../state/preferences";
import { providers } from "../../state/providers";
import { endedEarly } from "../../viz/format";
import { blankForm, configFrom, formFrom, type FormValues, sameSetup } from "./form";

/** Everything a save keeps, to tell whether there is something new to save. */
interface Content {
  space: string | null;
  newSpace: string | null;
  name: string;
  /** The setup as JSON, as two of them are the same when they ask for the same. */
  setup: string;
}
const sameContent = (a: Content, b: Content): boolean =>
  a.space === b.space && a.newSpace === b.newSpace && a.name === b.name && a.setup === b.setup;

/** Whether a run that ended early left something to lose: an answer, or anything else the endpoint gave. */
export const holdsResults = ({ status, headline, usage }: Pick<Simulation, "status" | "headline" | "usage">): boolean =>
  endedEarly(status) && (headline !== null || usage.calls > usage.failedCalls);

/** The space a new simulation starts in when none was asked for: the one used last. */
const usualSpace = (): string | null => simulations()[0]?.spaceId ?? spaces().at(-1)?.id ?? null;

/** The model a setup starts with on an endpoint: its default, else the one used on it last. */
export const usualModel = ({ id, defaultModel }: Provider): string => defaultModel || (lastModels.get()[id] ?? "");

/** What a new form holds: nothing but the endpoint used last, and its model. */
function newForm(): FormValues {
  const usual = providers().find((one) => one.id === lastEndpoint.get()) ?? providers()[0];
  return usual ? { ...blankForm(), providerId: usual.id, model: usualModel(usual) } : blankForm();
}

/** What the form holds, what the core has of it, and what differs between the two. */
export function createDraft(saved: Simulation | null, spaceId: string | null) {
  const form = signal<FormValues>(saved ? formFrom(saved.config) : untracked(newForm));
  const name = signal(saved?.name ?? "");
  const space = signal<string | null>(saved?.spaceId ?? spaceId ?? usualSpace());
  /** The name of a space to create with the simulation, or `null` to use `space`. */
  const newSpace = signal<string | null>(!saved && spaces().length === 0 ? "My simulations" : null);
  const id = signal<string | null>(saved?.id ?? null);

  /** The setup as JSON. It stays the same while an edit changes nothing that is sent. */
  const setup = computed(() => JSON.stringify(configFrom(form())));
  const config = computed(() => JSON.parse(setup()) as SimulationConfig);
  const content = computed<Content>(() => ({ space: space(), newSpace: newSpace(), name: name(), setup: setup() }));
  const savedContent = signal<Content>(untracked(content));
  /** The setup as the core has it. */
  let savedConfig: SimulationConfig | null = saved ? untracked(config) : null;
  /** The simulation as the core answered last. Its revision tells whether someone else changed it since. */
  let stored: Simulation | null = saved;
  /** The name a simulation nobody named was given, which follows its question while the form is open. */
  let givenName: string | null = null;
  /** Whether saving now deletes what the last run collected. */
  let discards = saved !== null && holdsResults(saved);

  // A name or a space given in the sidebar meanwhile. What was typed here stays.
  effect(() => {
    const listed = simulations().find((one) => one.id === id());
    if (!listed) return;
    queueMicrotask(() => {
      const was = savedContent();
      const renamed = listed.name !== (givenName ?? was.name);
      if (!renamed && listed.spaceId === was.space) return;
      const nameNow = renamed ? listed.name : was.name;
      if (renamed) givenName = null;
      batch(() => {
        if (name() === was.name) name.set(nameNow);
        if (space() === was.space) space.set(listed.spaceId);
        savedContent.set({ ...was, space: listed.spaceId, name: nameNow });
      });
      if (stored) stored = { ...stored, name: listed.name, spaceId: listed.spaceId };
    });
  });

  return {
    form,
    name,
    space,
    newSpace,
    /** The simulation the form is of, or `null` before the first save. */
    id: (): string | null => id(),
    config,
    /** The endpoint chosen, unless there is none or it was deleted. */
    provider: computed(() => providers().find((one) => one.id === form().providerId) ?? null),
    dirty: computed(() => !sameContent(content(), savedContent())),
    hasResults: (): boolean => discards,
    discardsResults: (): boolean => discards && savedConfig !== null && !sameSetup(config(), savedConfig),
    /** Whether the core has the setup `sent` already. */
    isSaved: (sent: SimulationConfig): boolean => savedConfig !== null && sameSetup(sent, savedConfig),
    stored: (): Simulation | null => stored,
    /** Goes on from a newer answer of the core that changes nothing the form shows. */
    catchUp: (theirs: Simulation): void => void (stored = theirs),
    /** Lets go of what is typed here, so that leaving this form asks nothing. */
    letGo: (): void => savedContent.set(content()),
    /**
     * Takes note that the core has the setup `sent` as `answer`. What was typed while the request ran is not saved
     * yet. `named` says whether the person knows the simulation by the name it has, rather than by its question.
     */
    keep: (answer: Simulation, sent: SimulationConfig, named: boolean): void => {
      if (savedConfig === null || !sameSetup(sent, savedConfig) || answer.id !== stored?.id) discards = false;
      savedConfig = sent;
      stored = answer;
      const shownName = named ? answer.name : "";
      givenName = named ? null : answer.name;
      batch(() => {
        id.set(answer.id);
        name.set(shownName);
        savedContent.set({ space: answer.spaceId, newSpace: null, name: shownName, setup: JSON.stringify(sent) });
      });
    },
  };
}

export type Draft = ReturnType<typeof createDraft>;

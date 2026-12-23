import { cleanup, effect, resource, signal, untracked, View, type ScrollRef } from "nsh";
import { Application, currentWindow } from "nsh/desktop";
import { type ApiError, normalizeError, request } from "../../api/client";
import type { Simulation } from "../../api/types";
import { offerForm } from "../../state/open-form";
import { providersState, refreshProviders } from "../../state/providers";
import { simulations } from "../../state/library";
import { guardNavigation, openSimulation, route } from "../../state/router";
import { Button, Column, Dialog, EmptyState, PageScroll } from "../../ui";
import { DiscussionSection } from "./DiscussionSection";
import { FormFooter } from "./FormFooter";
import { AdvancedSection, ModelSection } from "./ModelSections";
import { OutcomesSection } from "./OutcomesSection";
import { PeopleSection } from "./PeopleSection";
import { BasicsSection, FactorsSection, QuestionSection } from "./ScenarioSections";
import { createSetup } from "./setup";
import { SetupSummary } from "./SetupSummary";

/** What the setup form edits. */
export type SetupFormProps = {
  /** The draft to edit, or `null` for a simulation that does not exist yet. */
  simulationId: string | null;
  /** The space a new simulation starts in, or `null` to let the person choose. */
  spaceId: string | null;
};

/** A way out of the form that waits for the person to decide about unsaved changes. */
interface Leaving {
  go: () => void;
  stay?: () => void;
}

function Editor(props: { saved: Simulation | null; spaceId: string | null; onReload: (theirs: Simulation) => void }) {
  const setup = createSetup(
    untracked(() => props.saved),
    untracked(() => props.spaceId),
    // A new simulation that is saved by now has a page of its own, which reads it afresh.
    (theirs) => (props.saved === null ? openSimulation(theirs.id) : props.onReload(theirs)),
  );
  let scroller: ScrollRef | undefined;
  let scrolledTo = setup.startScroll;
  const leaving = signal<Leaving | null>(null);
  const discarding = signal<"save" | "run" | null>(null);

  if (setup.startScroll > 0) {
    setTimeout(() => scroller?.scrollTo({ y: setup.startScroll, animated: false }), 0);
  }

  // The plus of another space, while this page is open: the new simulation goes there.
  effect(() => {
    const { spaceId } = props;
    if (props.saved === null && spaceId !== null) {
      untracked(() => {
        if (setup.id() === null && setup.space() !== spaceId) {
          queueMicrotask(() => setup.chooseSpace({ id: spaceId }));
        }
      });
    }
  });

  /** Whether leaving now would lose something. What was deleted meanwhile has nothing to save. */
  const unsaved = (): boolean =>
    setup.dirty() && (setup.id() === null || simulations().some((one) => one.id === setup.id()));

  cleanup(
    guardNavigation((next, proceed) => {
      const now = route();
      const samePage =
        now.page === "new-simulation" && next.page === "new-simulation" && now.simulationId === next.simulationId;
      if (samePage || !unsaved()) return true;
      leaving.set({ go: proceed });
      return false;
    }),
  );
  // Closing the window or quitting asks the same question.
  const window = currentWindow();
  window.on("closePress", () => {
    if (unsaved()) leaving.set({ go: () => window.close() });
  });
  effect(() => {
    const ask = unsaved();
    window.set({ closeOnPress: !ask });
    if (!ask) return;
    return Application.on("quitRequest", () =>
      leaving.set({ go: () => Application.quit(), stay: () => Application.cancelQuitRequest() }),
    );
  });
  cleanup(() => window.set({ closeOnPress: true }));

  const save = async (): Promise<void> => {
    const wasNew = props.saved === null;
    if (!(await setup.save()) || !wasNew) return;
    setup.rememberPlace(scrolledTo);
    const id = setup.id();
    if (id !== null) openSimulation(id);
  };
  const finishDiscarding = (): void => {
    const action = discarding();
    discarding.set(null);
    if (action === "save") void save();
    if (action === "run") void setup.run();
  };
  const settle = (how: "save" | "discard" | "stay"): void => {
    const way = leaving();
    leaving.set(null);
    if (!way) return;
    if (how === "stay") way.stay?.();
    if (how === "discard") way.go();
    if (how === "save") void setup.save().then((done) => (done ? way.go() : way.stay?.()));
  };

  const askToSave = () => (setup.discardsResults() ? discarding.set("save") : void save());
  const askToRun = () => (setup.hasResults() ? discarding.set("run") : void setup.run());
  cleanup(offerForm({ simulationId: setup.id, save: askToSave, run: askToRun }));

  return (
    <View class="flex-1">
      <PageScroll
        testID="setup-form"
        ref={(view) => (scroller = view)}
        onScroll={(offset) => (scrolledTo = offset)}
      >
        <Column class="gap-10 pb-10 pt-4">
          <BasicsSection setup={setup} />
          <QuestionSection setup={setup} />
          <FactorsSection setup={setup} />
          <PeopleSection setup={setup} />
          <OutcomesSection setup={setup} />
          <DiscussionSection setup={setup} />
          <ModelSection setup={setup} />
          <AdvancedSection setup={setup} />
        </Column>
      </PageScroll>
      <FormFooter setup={setup} onSave={askToSave} onRun={askToRun} />
      <Dialog
        open={leaving() !== null}
        onClose={() => settle("stay")}
        title={setup.id() === null ? "Save this setup as a draft?" : "Save your changes?"}
        message={
          setup.discardsResults()
            ? "The new setup has not been saved. Saving it deletes what the last run collected."
            : "What you entered is lost if you leave without saving."
        }
        alternative={{ label: "Leave without saving", onPress: () => settle("discard") }}
        action="Save draft"
        onAction={() => settle("save")}
      />
      <Dialog
        open={discarding() !== null}
        onClose={() => discarding.set(null)}
        title="Delete the earlier results?"
        message={
          discarding() === "run"
            ? "Running again starts over and deletes what the last run collected. To keep it, duplicate the simulation and run the copy."
            : "The answers of the last run belong to the old setup, so saving the new one deletes them. To keep them, duplicate the simulation and change the copy."
        }
        action={discarding() === "run" ? "Delete and run" : "Delete and save"}
        destructive
        onAction={finishDiscarding}
      />
      <Dialog
        open={setup.conflict() !== null}
        onClose={() => setup.settleConflict("cancel")}
        title="This setup was changed somewhere else"
        message={
          setup.conflict()?.ran
            ? "Another window or an agent ran it after you opened it. Keeping yours deletes what that run collected."
            : "Another window or an agent saved a change after you opened it."
        }
        alternative={{ label: "Load theirs", onPress: () => setup.settleConflict("theirs") }}
        action="Keep mine"
        onAction={() => setup.settleConflict("mine")}
      />
    </View>
  );
}

/**
 * The form that sets a simulation up: space, name, question, factors, people, outcomes, discussion,
 * model, and the bar with the estimate, Save draft and Run. The New simulation page shows it empty and
 * the simulation page shows it for a draft. A simulation that is running or complete shows its setup to read.
 */
export function SetupForm(props: SetupFormProps) {
  void refreshProviders();
  const loaded = resource(
    () => props.simulationId,
    async (id) => ({ id, simulation: await request("simulations/get", { id }) }),
  );
  const failure = (): ApiError | null => (loaded.error() ? normalizeError(loaded.error()) : null);
  /** A newer version than `loaded`, which someone else saved while the form was open. */
  const newer = signal<{ than: Simulation; simulation: Simulation } | null>(null);
  /** The one form to show, by the simulation it is for. Another simulation gets a form of its own. */
  const forms = (): { key: string; saved: Simulation | null }[] => {
    if (providersState() === "loading") return [];
    if (props.simulationId === null) return [{ key: "new", saved: null }];
    const now = loaded();
    if (now?.id !== props.simulationId) return [];
    const saved = newer()?.than === now.simulation ? newer()!.simulation : now.simulation;
    return [{ key: `${now.id} ${saved.revision}`, saved }];
  };
  const fixed = (saved: Simulation | null) => saved?.status === "completed" || saved?.status === "running";
  return (
    <If
      when={failure() !== null}
      else={
        <Each of={forms()} key={(form) => form.key}>
          {(form) => (
            <If
              when={fixed(form().saved)}
              else={
                <Editor
                  saved={form().saved}
                  spaceId={props.spaceId}
                  onReload={(simulation) => newer.set({ than: loaded()!.simulation, simulation })}
                />
              }
            >
              <SetupSummary simulation={form().saved!} />
            </If>
          )}
        </Each>
      }
    >
      <EmptyState title="The setup could not be read" message={failure()?.message ?? ""}>
        <Button label="Try again" onPress={() => void loaded.refetch()} />
      </EmptyState>
    </If>
  );
}

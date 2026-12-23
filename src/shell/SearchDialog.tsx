import { computed, keymap, Scroll, signal, Text, View } from "nsh";
import { Dialog, Input } from "nsh/base";
import { Search } from "nsh-icon-lucide";
import type { SimulationSummary } from "../api/types";
import { simulations, spaces } from "../state/library";
import { openSimulation, openSpace } from "../state/router";
import { Icon, Row } from "../ui";
import { closeSearch, searchOpen, searchText, setSearchText } from "./commands";

interface Result {
  id: string;
  name: string;
  detail: string;
  /** The question, where the words are in it rather than in the name. */
  question?: string;
  open: () => void;
}

const MOST_RESULTS = 50;

const results = computed<Result[]>(() => {
  const words = searchText().trim().toLowerCase().split(/\s+/).filter(Boolean);
  const matches = (name: string) => words.every((word) => name.toLowerCase().includes(word));
  const spaceName = (id: string) => spaces().find((s) => s.id === id)?.name ?? "";
  const simulationResult = (s: SimulationSummary, question?: string): Result => ({
    id: s.id,
    name: s.name,
    detail: spaceName(s.spaceId),
    question,
    open: () => openSimulation(s.id),
  });
  const byName = simulations().filter((s) => matches(s.name));
  const byQuestion = simulations().filter((s) => !byName.includes(s) && matches(`${s.name} ${s.question}`));
  // A space's name finds its simulations too, after those named so themselves.
  const bySpace = simulations().filter((s) => !byName.includes(s) && !byQuestion.includes(s) && matches(`${s.name} ${spaceName(s.spaceId)}`));
  return [
    ...byName.map((s) => simulationResult(s)),
    ...spaces()
      .filter((s) => matches(s.name))
      .map((s) => ({ id: s.id, name: s.name, detail: "Space", open: () => openSpace(s.id) })),
    ...byQuestion.map((s) => simulationResult(s, s.question)),
    ...bySpace.map((s) => simulationResult(s)),
  ].slice(0, MOST_RESULTS);
});

function choose(result: Result | undefined): void {
  if (!result) return;
  closeSearch();
  result.open();
}

function SearchPanel() {
  const active = signal(0);
  const step = (by: number): void => {
    const count = results().length;
    if (count > 0) active.set((active() + by + count) % count);
  };
  keymap.bind({ down: () => step(1), up: () => step(-1) }, { when: "always", repeat: true });
  return (
    <>
      <View class="h-11 flex-row items-center gap-2 border-b border-border px-4">
        <Icon icon={Search} />
        <Input
          testID="search-field"
          accessibilityLabel="Search spaces and simulations"
          placeholder="Search spaces and simulations"
          value={searchText()}
          onChange={({ value }) => {
            setSearchText(value);
            active.set(0);
          }}
          onSubmit={() => choose(results()[active()])}
          autoFocus
          autoCorrect={false}
          autoCapitalize="none"
          submitBehavior="submit"
          class="h-10 flex-1 text-sm text-foreground placeholder:text-subtle-foreground"
        />
      </View>
      <If
        when={results().length > 0}
        else={
          <Text class="px-4 py-6 text-center text-sm text-muted-foreground">
            {searchText().trim() ? `Nothing matches “${searchText().trim()}”` : "There is nothing to search yet"}
          </Text>
        }
      >
        <Scroll class="max-h-[330px]">
          <View class="gap-0.5 p-2">
            <Each of={results()} key={(result) => result.id}>
              {(result, index) => (
                <Row
                  label={result().name}
                  detail={result().detail}
                  below={result().question}
                  selected={active() === index()}
                  onPress={() => choose(result())}
                />
              )}
            </Each>
          </View>
        </Scroll>
      </If>
    </>
  );
}

/** Finds a space by its name, and a simulation by its name or its question. The arrows move through the results while the field keeps the focus. */
export function SearchDialog() {
  return (
    <Dialog
      open={searchOpen()}
      onOpenChange={({ open }) => {
        if (!open) closeSearch();
      }}
      animation="fade"
      accessibilityLabel="Search"
      backdropClass="bg-backdrop"
      class="mx-auto mt-[120px] w-[520px] self-center overflow-hidden rounded-(--radius-sheet) border border-border bg-popover shadow-xl"
    >
      <SearchPanel />
    </Dialog>
  );
}

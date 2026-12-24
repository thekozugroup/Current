import { computed, keymap, Scroll, signal, Text, View, type ScrollRef, type ViewRef } from "nsh";
import { Dialog, Input } from "nsh/base";
import { Search } from "nsh-icon-lucide";
import { askFor } from "../state/arrival";
import { simulations, spaces } from "../state/library";
import { openSimulation, openSpace } from "../state/router";
import { counted, grown, Icon, Row, Spoken } from "../ui";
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

/** What the words find, the best first. */
function find(text: string): Result[] {
  const words = text.trim().toLowerCase().split(/\s+/).filter(Boolean);
  const matches = (name: string) => words.every((word) => name.toLowerCase().includes(word));
  const names = new Map(spaces().map(({ id, name }) => [id, name]));
  const byName: Result[] = [];
  const byQuestion: Result[] = [];
  // A space's name finds its simulations too, after those named so themselves.
  const bySpace: Result[] = [];
  for (const { id, name, question, spaceId } of simulations()) {
    const detail = names.get(spaceId) ?? "";
    const found: Result = { id, name, detail, open: () => openSimulation(id) };
    if (matches(name)) byName.push(found);
    else if (matches(`${name} ${question}`)) byQuestion.push({ ...found, question });
    else if (matches(`${name} ${detail}`)) bySpace.push(found);
  }
  const ofSpaces = spaces()
    .filter(({ name }) => matches(name))
    .map(({ id, name }): Result => ({ id, name, detail: "Space", open: () => openSpace(id) }));
  return [...byName, ...ofSpaces, ...byQuestion, ...bySpace].slice(0, MOST_RESULTS);
}

function choose(result: Result | undefined): void {
  if (!result) return;
  closeSearch();
  // The control that the search was opened from may be on the page that goes.
  askFor("page", result.id);
  result.open();
}

/** What a screen reader says of a result: where it is, and the question that was found. */
const spoken = ({ name, detail, question }: Result): string => [name, detail, question].filter(Boolean).join(", ");

const nothingFound = (): string =>
  searchText().trim() ? `Nothing matches “${searchText().trim()}”` : "Nothing to search yet";

/** Made each time the search opens, so that nothing is looked for while it is closed. */
function SearchPanel() {
  const results = computed(() => find(searchText()));
  const active = signal(0);
  let scroll: ScrollRef | undefined;
  const list = signal<ViewRef | null>(null);
  /** The rows on screen by the id of their result. */
  const rows = signal<ReadonlyMap<string, ViewRef>>(new Map());
  const activeRow = (): ViewRef | null => rows().get(results()[active()]?.id ?? "") ?? null;
  const step = (by: number): void => {
    const count = results().length;
    if (count === 0) return;
    active.set((active() + by + count) % count);
    activeRow()?.reveal({ vertical: "nearest", animated: false });
  };
  keymap.bind({ down: () => step(1), up: () => step(-1) }, { when: "always", repeat: true });
  return (
    <>
      <View class="flex-row items-center gap-2 border-b border-border px-4" style={{ height: grown(44) }}>
        <Icon icon={Search} />
        <Input
          testID="search-field"
          role="combobox"
          accessibilityLabel="Search spaces and simulations"
          accessibilityState={{ expanded: results().length > 0 }}
          accessibilityControls={list()}
          accessibilityActiveDescendant={activeRow()}
          placeholder="Search spaces and simulations"
          value={searchText()}
          onChange={({ value }) => {
            setSearchText(value);
            active.set(0);
            scroll?.scrollTo({ y: 0, animated: false });
          }}
          onSubmit={() => choose(results()[active()])}
          autoFocus
          autoCorrect={false}
          autoCapitalize="none"
          submitBehavior="submit"
          class="self-stretch flex-1 text-sm text-foreground placeholder:text-subtle-foreground"
        />
      </View>
      <Spoken text={results().length > 0 ? counted(results().length, "result", "results") : nothingFound()} />
      <If
        when={results().length > 0}
        else={
          <Text class="px-4 py-6 text-center text-sm text-muted-foreground">
            {nothingFound()}
          </Text>
        }
      >
        <Scroll ref={(shown: ScrollRef) => (scroll = shown)} style={{ maxHeight: grown(330) }}>
          <View ref={(shown: ViewRef) => list.set(shown)} role="listbox" accessibilityLabel="Results" class="gap-0.5 p-2">
            <Each of={results()} key={(result) => result.id}>
              {(result, index) => (
                <Row
                  option
                  ref={(row) => rows.set(new Map(rows()).set(result().id, row))}
                  spokenLabel={spoken(result())}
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

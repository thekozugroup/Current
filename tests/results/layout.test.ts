/** The arrangement of the widgets: where they go, what changes it, and what is kept. */
import { signal } from "nsh";
import { describe, expect, test } from "nsh/test";
import {
  addWidget, arrangedAfter, columnsFor, defaultFor, defaultLayout, GAP, missingWidgets, moveWidget, outcomeSettings, place, readLayout, removeWidget,
  resizeWidget, sizesOf, spanOf, type Unfilled, type Widget, widgetId, type WidgetKind, widgetKinds, type WidgetSize, writeLayout,
} from "../../src/pages/simulation/dashboard/layout";
import { changeLayout, followDashboard, keepArranged, layout, redo, setColumns, setEditing, undo } from "../../src/pages/simulation/dashboard/layout-store";
import { dashboardLayout, isStoredLayout } from "../../src/state/preferences";

const ids = (layout: readonly Widget[]) => layout.map(widgetId);
const mixes: WidgetSize[][] = [
  defaultLayout.map(({ size }) => size),
  ["large", "large", "small", "large", "medium", "small", "small"],
  ["medium", "small", "medium", "small", "medium", "small", "large"],
  Array.from({ length: 23 }, (_, index) => (["small", "medium", "large"] as const)[(index * 7) % 3]),
  [],
];

describe("placing widgets", () => {
  for (let columns = 2; columns <= 8; columns++) {
    test(`nothing overlaps or leaves a grid of ${columns}`, () => {
      for (const sizes of mixes) {
        const { places, rows } = place(sizes, columns);
        const taken = new Set<string>();
        places.forEach(({ column, row }, index) => {
          const span = spanOf(sizes[index]);
          expect(column >= 0 && column + span.columns <= columns && row >= 0 && row + span.rows <= rows).toBe(true);
          for (let x = column; x < column + span.columns; x++) {
            for (let y = row; y < row + span.rows; y++) {
              expect(taken.has(`${x},${y}`)).toBe(false);
              taken.add(`${x},${y}`);
            }
          }
        });
        expect(place(sizes, columns)).toEqual({ places, rows });
      }
    });
  }

  test("a later small widget fills a hole", () => {
    expect(place(["small", "large", "medium", "small"], 3).places).toEqual([
      { column: 0, row: 0 },
      { column: 1, row: 0 },
      { column: 0, row: 2 },
      { column: 0, row: 1 },
    ]);
  });

  test("the default begins with the report's headline, and has the first figure beside it", () => {
    for (let columns = 3; columns <= 8; columns++) {
      const layout = defaultFor(columns);
      expect(`${widgetId(layout[0])} ${layout[0].size}`).toBe("report medium");
      expect(layout[1].kind).toBe("support");
      const { places } = place(layout.map(({ size }) => size), columns);
      expect(places.slice(0, 2)).toEqual([{ column: 0, row: 0 }, { column: 2, row: 0 }]);
    }
  });

  test("the default has the same widgets at every width and leaves no hole", () => {
    for (let columns = 2; columns <= 8; columns++) {
      const layout = defaultFor(columns);
      expect(ids(layout).sort()).toEqual(ids(defaultLayout).sort());
      for (const widget of layout) expect(sizesOf(widget).includes(widget.size)).toBe(true);
      const units = layout.reduce((sum, { size }) => sum + spanOf(size).columns * spanOf(size).rows, 0);
      expect(`${columns}: ${place(layout.map(({ size }) => size), columns).rows * columns - units} free`).toBe(`${columns}: 0 free`);
    }
  });

  test("the default closes up around widgets that have nothing to show, small or left out", () => {
    const discussed: WidgetKind[] = ["changed", "voices", "posts", "activity"];
    const small = (...kinds: WidgetKind[]) => Object.fromEntries(kinds.map((kind) => [kind, "small"] as const));
    const cases: Unfilled[] = [
      { drawn: {}, gone: ["report", "themes"] },
      { drawn: {}, gone: ["decisions-all"] },
      { drawn: {}, gone: ["segments"] },
      { drawn: {}, gone: ["decisions-all", "segments"] },
      { drawn: {}, gone: ["report", "themes", "decisions-all", "segments"] },
      { drawn: { opinion: "medium" }, gone: discussed },
      { drawn: { opinion: "medium" }, gone: ["decisions-all", "segments", ...discussed] },
      { drawn: { opinion: "medium" }, gone: ["report", "themes", ...discussed] },
      { drawn: small("support", "sentiment", "agreement", "changed", "opinion", "tone", "segments"), gone: ["posts"] },
    ];
    for (const { drawn, gone } of cases) {
      for (let columns = 3; columns <= 8; columns++) {
        const sizes = defaultFor(columns, { drawn, gone })
          .filter((one) => !gone.includes(widgetId(one)))
          .map(({ kind, size }) => drawn[kind] ?? size);
        const units = sizes.reduce((sum, size) => sum + spanOf(size).columns * spanOf(size).rows, 0);
        const free = place(sizes, columns).rows * columns - units;
        const name = `${Object.keys(drawn).join()} drawn otherwise, ${gone.join()} gone, in ${columns}`;
        // The last row need not be full, but no more than half of it is empty.
        expect(`${name}: ${free <= Math.max(2, columns / 2) ? "closed" : `${free} free`}`).toBe(`${name}: closed`);
      }
    }
  });

  test("the units fill the width, from two columns to eight", () => {
    for (const [width, columns] of [[200, 2], [344, 2], [592, 3], [892, 5], [1312, 7], [3000, 8]]) {
      const grid = columnsFor(width);
      expect(grid.columns).toBe(columns);
      expect(Math.round(grid.unit * columns + GAP * (columns - 1))).toBe(width);
    }
  });
});

describe("an arrangement that is on screen", () => {
  const none = { drawn: {}, gone: [] };
  const early: Unfilled = { drawn: {}, gone: ["voices", "themes", "posts"] };
  const shown = ({ layout, gone }: ReturnType<typeof arrangedAfter>) => layout.filter((one) => !gone.includes(widgetId(one)));
  test("keeps what it shows, in order and size, and puts what comes later after it", () => {
    const start = arrangedAfter(null, null, 5, early);
    expect(start.layout).toEqual(defaultFor(5, early));
    const middle = arrangedAfter(start, null, 5, { ...early, gone: ["themes", "posts"] });
    expect(ids(shown(middle))).toEqual([...ids(shown(start)), "voices"]);
    const end = arrangedAfter(middle, null, 5, none);
    expect(shown(end).slice(0, shown(middle).length)).toEqual(shown(middle));
    expect(ids(shown(end)).slice(shown(middle).length)).toEqual(["themes", "posts"]);
    expect(ids(end.layout).sort()).toEqual(ids(defaultLayout).sort());
  });
  test("is the same as long as the same widgets are left out", () => {
    const start = arrangedAfter(null, null, 5, early);
    expect(arrangedAfter(start, null, 5, { ...early, drawn: { opinion: "medium" } })).toBe(start);
  });
  test("of one's own keeps what it shows too, and is as it was made on the next page and after a change", () => {
    const own = ["themes", "support", "voices", "tone"].map((kind): Widget => ({ kind: kind as WidgetKind, size: "small", outcome: null }));
    const start = arrangedAfter(null, own, 5, early);
    expect(start.layout).toEqual(own);
    const middle = arrangedAfter(start, own, 5, { ...early, gone: ["themes", "posts"] });
    expect(ids(shown(middle))).toEqual(["support", "tone", "voices"]);
    expect(ids(shown(arrangedAfter(middle, own, 5, none)))).toEqual(["support", "tone", "voices", "themes"]);
    // Its places do not follow the number of columns.
    expect(arrangedAfter(middle, own, 4, { ...early, gone: ["themes", "posts"] })).toBe(middle);
    expect(arrangedAfter(null, own, 5, none).layout).toEqual(own);
    const changed = own.slice(0, 3);
    expect(arrangedAfter(middle, changed, 5, none).layout).toEqual(changed);
  });
  test("starts over in another number of columns", () => {
    expect(arrangedAfter(arrangedAfter(null, null, 5, early), null, 4, none).layout).toEqual(defaultFor(4));
  });
});

test("reading the default leaves no trace, and what was drawn is what later widgets follow", () => {
  const gone = signal<Unfilled["gone"]>(["voices", "themes", "posts"]);
  const leave = followDashboard(() => ({ drawn: {}, gone: gone() }), () => {});
  setColumns(5);
  const read = () => ids(layout()!);
  const start = read();
  gone.set([]);
  expect(read()).toEqual(ids(defaultFor(5)));
  gone.set(["voices", "themes", "posts"]);
  expect(read()).toEqual(start);
  keepArranged();
  gone.set(["themes", "posts"]);
  expect(read().slice(-3)).toEqual(["voices", "themes", "posts"]);
  leave();
  expect(read()).toEqual(ids(defaultFor(5)));
});

describe("a change while a run goes on", () => {
  const small = (...kinds: WidgetKind[]) => kinds.map((kind): Widget => ({ kind, size: "small", outcome: null }));
  const stored = () => ids(readLayout(dashboardLayout.get()) ?? []);
  const shown = () => ids(layout()!);
  /** A dashboard on which the voices, and then the themes, came after the rest. */
  function late(own: Widget[] | null): () => void {
    dashboardLayout.set(own && writeLayout(own));
    setColumns(5);
    const gone = signal<Unfilled["gone"]>(["themes", "voices"]);
    const leave = followDashboard((widgets) => ({ drawn: {}, gone: gone().filter((id) => ids(widgets).includes(id)) }), () => {});
    keepArranged();
    for (const left of [["themes"], []]) {
      gone.set(left);
      keepArranged();
    }
    setEditing(true);
    return () => {
      leave();
      setEditing(false);
      dashboardLayout.set(null);
    };
  }
  const own = small("themes", "support", "voices", "tone");
  const changes: { name: string; id: string; to: (now: Widget[]) => Widget[]; kept: string[]; seen: string[] }[] = [
    { name: "resizing", id: "tone", to: (now) => resizeWidget(now, "tone", "medium"), kept: ["themes", "support", "voices", "tone"], seen: ["support", "tone", "voices", "themes"] },
    { name: "removing", id: "support", to: (now) => removeWidget(now, "support"), kept: ["themes", "voices", "tone"], seen: ["tone", "voices", "themes"] },
    { name: "adding", id: "activity", to: (now) => addWidget(now, small("activity")[0]), kept: ["themes", "support", "voices", "tone", "activity"], seen: ["support", "tone", "voices", "themes", "activity"] },
    { name: "moving", id: "tone", to: (now) => moveWidget(now, "tone", "support", "before"), kept: ["themes", "tone", "support", "voices"], seen: ["tone", "support", "voices", "themes"] },
  ];
  for (const { name, id, to, kept, seen } of changes) {
    test(`${name} a widget keeps the others in the order they were kept in, and on screen where they are`, () => {
      const leave = late(own);
      const before = ["support", "tone", "voices", "themes"];
      expect(shown()).toEqual(before);
      changeLayout(id, to, () => name);
      expect([stored(), shown()]).toEqual([kept, seen]);
      undo();
      expect([stored(), shown()]).toEqual([ids(own), before]);
      redo();
      expect([stored(), shown()]).toEqual([kept, seen]);
      leave();
    });
  }
  test("of the default keeps its order too", () => {
    const leave = late(null);
    const before = shown();
    expect(before.slice(-2)).toEqual(["voices", "themes"]);
    changeLayout("run", (now) => removeWidget(now, "run"), () => "removing");
    const others = (all: string[]) => all.filter((id) => id !== "run");
    expect([stored(), shown()]).toEqual([others(ids(defaultLayout)), others(before)]);
    leave();
  });
  test("is taken back on another dashboard as it was kept, not as the first one showed it", () => {
    const leave = late(own);
    changeLayout("tone", (now) => resizeWidget(now, "tone", "medium"), () => "resizing");
    const leaveNext = followDashboard(() => ({ drawn: {}, gone: [] }), () => {});
    undo();
    expect(shown()).toEqual(ids(own));
    leaveNext();
    leave();
  });
});

describe("changing the layout", () => {
  test("adds at the end, once", () => {
    const layout = removeWidget(defaultLayout, "tone");
    expect(ids(layout).includes("tone")).toBe(false);
    const added = addWidget(layout, { kind: "tone", size: "medium", outcome: null });
    expect(ids(added).at(-1)).toBe("tone");
    expect(addWidget(added, { kind: "tone", size: "small", outcome: null })).toEqual(added);
    expect(defaultLayout.length).toBe(15);
  });

  test("takes only a size the widget has", () => {
    expect(resizeWidget(defaultLayout, "support", "medium")[1].size).toBe("medium");
    expect(resizeWidget(defaultLayout, "support", "large")[1].size).toBe("small");
  });

  test("moves before and after another, in both directions", () => {
    const start = (["support", "sentiment", "agreement", "changed"] as const).map((kind): Widget => ({ kind, size: "small", outcome: null }));
    expect(ids(moveWidget(start, "changed", "sentiment", "before"))).toEqual(["support", "changed", "sentiment", "agreement"]);
    expect(ids(moveWidget(start, "support", "agreement", "after"))).toEqual(["sentiment", "agreement", "support", "changed"]);
    expect(ids(moveWidget(start, "support", "support", "after"))).toEqual(ids(start));
    expect(ids(moveWidget(start, "support", "tone", "after"))).toEqual(ids(start));
  });

  test("every widget has two sizes or more, but all outcomes together only the large one", () => {
    for (const kind of widgetKinds) expect(sizesOf({ kind, outcome: kind === "decisions" ? 0 : null }).length >= 2).toBe(true);
    expect([...sizesOf({ kind: "decisions", outcome: null })]).toEqual(["large"]);
    expect([...sizesOf({ kind: "opinion", outcome: null })]).toEqual(["medium", "large"]);
    expect([...sizesOf({ kind: "tone", outcome: null })]).toEqual(["small", "medium"]);
  });

  test("offers Decisions for all outcomes and for each the simulation has", () => {
    const offered = (outcomes: number) => ids(missingWidgets([], outcomes) as Widget[]).filter((id) => id.startsWith("decisions"));
    expect(offered(0)).toEqual(["decisions-all"]);
    expect(offered(1)).toEqual(["decisions-all", "decisions-1"]);
    expect(offered(3).length).toBe(4);
    expect(offered(8).length).toBe(9);
    expect(outcomeSettings(3)).toEqual([null, 0, 1, 2]);
  });
});

describe("keeping the layout", () => {
  test("reads back what it wrote", () => {
    const layout: Widget[] = [{ kind: "decisions", size: "medium", outcome: 2 }, { kind: "tone", size: "small", outcome: null }];
    expect(readLayout(writeLayout(layout))).toEqual(layout);
    expect(readLayout(writeLayout([]))).toEqual([]);
  });

  test("drops what it does not know, and what is there twice", () => {
    const widgets = [
      { kind: "tone", size: "small", outcome: null },
      { kind: "tone", size: "medium", outcome: null },
      { kind: "weather", size: "small", outcome: null },
      { kind: "constructor", size: "small" },
      { kind: "support", size: "large", outcome: null },
      { kind: "support", size: "small", outcome: 1 },
      { kind: "decisions", size: "medium", outcome: 9 },
      { kind: "decisions", size: "medium", outcome: null },
      { kind: "run", size: "small" },
      null, 7, "tone", [],
    ];
    expect(ids(readLayout({ version: 1, widgets })!)).toEqual(["tone", "run"]);
  });

  test("falls back to the default", () => {
    const damaged = [null, undefined, "", 7, [], {}, { version: 2, widgets: [] }, { version: 1 }, { version: 1, widgets: [{ kind: "weather" }] }];
    for (const stored of damaged) expect(isStoredLayout(stored) ? readLayout(stored) : null).toBe(null);
    expect(damaged.map(isStoredLayout)).toEqual([false, false, false, false, false, false, true, false, true]);
  });
});

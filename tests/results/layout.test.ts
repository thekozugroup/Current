/** The arrangement of the widgets: where they go, what changes it, and what is kept. */
import { describe, expect, test } from "nsh/test";
import {
  addWidget, columnsFor, defaultFor, defaultLayout, GAP, isPresent, missingWidgets, moveWidget, outcomeSettings, place, readLayout, removeWidget,
  resizeWidget, sizesOf, spanOf, type Widget, widgetId, widgetKinds, type WidgetSize, writeLayout,
} from "../../src/pages/simulation/dashboard/layout";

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

  test("the default gives the four headline figures the first row of four columns", () => {
    expect(place(defaultLayout.map(({ size }) => size), 4).places.slice(0, 6)).toEqual([
      { column: 0, row: 0 }, { column: 1, row: 0 }, { column: 2, row: 0 }, { column: 3, row: 0 },
      { column: 0, row: 1 }, { column: 2, row: 1 },
    ]);
  });

  test("the default has the same widgets at every width and leaves no hole", () => {
    for (let columns = 2; columns <= 8; columns++) {
      const layout = defaultFor(columns);
      expect(ids(layout).sort()).toEqual(ids(defaultLayout).sort());
      for (const widget of layout) expect(sizesOf(widget).includes(widget.size)).toBe(true);
      const units = layout.reduce((sum, { size }) => sum + spanOf(size).columns * spanOf(size).rows, 0);
      expect(`${columns}: ${place(layout.map(({ size }) => size), columns).rows * columns - units} free`).toBe(`${columns}: 0 free`);
      expect(layout[0].kind).toBe("support");
    }
  });

  test("the default closes up around widgets that have nothing to show", () => {
    for (const spare of [["decisions"], ["report", "themes"], ["decisions", "segments"], ["changed", "voices", "posts", "activity"]] as const) {
      for (let columns = 3; columns <= 8; columns++) {
        const layout = defaultFor(columns, spare);
        const sizes = layout.map(({ kind, size }) => ((spare as readonly string[]).includes(kind) ? "small" : size));
        const units = sizes.reduce((sum, size) => sum + spanOf(size).columns * spanOf(size).rows, 0);
        const free = place(sizes, columns).rows * columns - units;
        expect(`${spare.join()} in ${columns}: ${free <= 2 ? "closed" : `${free} free`}`).toBe(`${spare.join()} in ${columns}: closed`);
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
    expect(resizeWidget(defaultLayout, "support", "medium")[0].size).toBe("medium");
    expect(resizeWidget(defaultLayout, "support", "large")[0].size).toBe("small");
  });

  test("moves before and after another, in both directions", () => {
    const start = defaultLayout.slice(0, 4);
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
    const third: Widget = { kind: "decisions", size: "small", outcome: 2 };
    expect([0, 1, 3, 8].map((outcomes) => isPresent(third, outcomes))).toEqual([false, false, true, true]);
    expect(isPresent({ ...third, outcome: null, size: "large" }, 0)).toBe(true);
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
    expect(ids(readLayout(JSON.stringify({ version: 1, widgets }))!)).toEqual(["tone", "run"]);
  });

  test("falls back to the default", () => {
    const damaged = [null, "", "{", "null", "7", "[]", '{"version":2,"widgets":[]}', '{"version":1}', '{"version":1,"widgets":[{"kind":"weather"}]}'];
    for (const text of damaged) expect(readLayout(text)).toBe(null);
  });
});

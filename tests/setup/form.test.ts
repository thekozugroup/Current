import { describe, expect, test } from "nsh/test";
import {
  blankForm,
  configFrom,
  errorsFrom,
  formFrom,
  inputOf,
  nameFrom,
  newEvent,
  newFactor,
  newOutcome,
  newSegment,
  sameSetup,
  shareTotal,
  splitEvenly,
  type FormValues,
  withoutSegment,
  withSegment,
} from "../../src/pages/setup/form";

const filled = (): FormValues => ({
  ...blankForm(),
  question: "Will residents use the pool more if it opens at 6 am?",
  factors: [{ ...newFactor(), name: "Opening time", value: "6 am, down from 8 am" }],
  providerId: "p1",
  model: "gpt-5-mini",
});

describe("what the form sends", () => {
  test("starts with 24 people, 6 rounds and nothing else", () => {
    const config = configFrom(blankForm());
    expect(config.population).toEqual({ size: 24, segments: [] });
    expect(config.rounds).toBe(6);
    expect(config.factors).toEqual([]);
    expect(config.activeShare).toBe(0.6);
    expect(config.stabilityCheck).toBe(true);
  });

  test("leaves out empty rows and options, and an empty note", () => {
    const form = filled();
    form.factors = [...form.factors.map((factor) => ({ ...factor, note: "  " })), newFactor()];
    form.outcomes = [{ ...newOutcome(), prompt: "Will you go?" }];
    form.outcomes[0]!.options[0]!.text = "Yes";
    const config = configFrom(form);
    expect(config.factors.length).toBe(1);
    expect(config.factors[0]!.note).toBe(null);
    expect(config.outcomes[0]!.options).toEqual(["Yes"]);
    expect(config.outcomes[0]!.scaleMin).toBe(null);
  });

  test("sends only what the kind of an outcome uses", () => {
    const scale = { ...newOutcome(), kind: "scale" as const, prompt: "How likely?", minLabel: "Never" };
    const [sent] = configFrom({ ...filled(), outcomes: [scale] }).outcomes;
    expect(sent).toEqual({
      id: scale.id,
      kind: "scale",
      prompt: "How likely?",
      options: [],
      scaleMin: 0,
      scaleMax: 10,
      minLabel: "Never",
      maxLabel: null,
    });
  });

  test("leaves events out while there are no rounds", () => {
    const form = { ...filled(), events: [{ ...newEvent(2), content: "The pool closes for repairs." }] };
    expect(configFrom(form).events.length).toBe(1);
    expect(configFrom({ ...form, rounds: 0 }).events).toEqual([]);
  });

  test("gives back what was saved", () => {
    const form = {
      ...filled(),
      segments: [{ ...newSegment(), name: "Swimmers", share: 100 }],
      outcomes: [{ ...newOutcome(), kind: "open" as const, prompt: "Why?" }],
      events: [{ ...newEvent(3), content: "News" }],
      seed: 7,
    };
    const config = configFrom(form);
    expect(sameSetup(configFrom(formFrom(config)), config)).toBe(true);
  });
});

describe("messages", () => {
  test("go to the row they are about, whichever place it has", () => {
    const form = filled();
    form.factors = [newFactor(), ...form.factors];
    const config = configFrom(form);
    expect(inputOf("config.factors[0].name", config)).toBe(`factors.${form.factors[1]!.id}.name`);
    expect(inputOf("config.population.size", config)).toBe("size");
    expect(inputOf("config.population.segments", config)).toBe("shares");
    expect(inputOf("name", config)).toBe("name");
  });

  test("keep the first one for an input", () => {
    const errors = errorsFrom(
      [
        { field: "config.providerId", message: "The endpoint was deleted." },
        { field: "config.providerId", message: "Another one." },
      ],
      configFrom(filled()),
    );
    expect(errors).toEqual({ providerId: "The endpoint was deleted." });
  });
});

test("adds up the shares there are", () => {
  const segments = [40, 40].map((share) => ({ ...newSegment(), share }));
  expect(shareTotal(segments)).toBe(80);
  expect(shareTotal([])).toBe(null);
});

test("splits 100 into whole shares", () => {
  const shares = (count: number) => splitEvenly(Array.from({ length: count }, newSegment)).map(({ share }) => share);
  expect(shares(3)).toEqual([34, 33, 33]);
  expect(shares(1)).toEqual([100]);
  expect(shares(12).reduce((sum: number, share) => sum + (share ?? 0), 0)).toBe(100);
});

test("keeps even shares even, and gives a new segment what is left otherwise", () => {
  const shares = (segments: { share: number | null }[]) => segments.map(({ share }) => share);
  const two = withSegment(withSegment([], newSegment()), newSegment());
  expect(shares(two)).toEqual([50, 50]);
  const three = withSegment(two, newSegment());
  expect(shares(three)).toEqual([34, 33, 33]);
  expect(shares(withoutSegment(three, three[0]!.id))).toEqual([50, 50]);
  const uneven = two.map((segment, index) => ({ ...segment, share: index === 0 ? 60 : 25 }));
  expect(shares(withSegment(uneven, newSegment()))).toEqual([60, 25, 15]);
  expect(shares(withoutSegment(uneven, uneven[0]!.id))).toEqual([25]);
});

test("names a simulation after its question", () => {
  expect(nameFrom("")).toBe("Untitled simulation");
  expect(nameFrom("  Will it work? ")).toBe("Will it work");
  const long = nameFrom("How will residents react if the town library closes on Mondays to stay open longer?");
  expect(long).toBe("How will residents react if the town library closes on…");
});

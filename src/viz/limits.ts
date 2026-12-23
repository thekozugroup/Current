/**
 * The limits of the engine that the interface draws or names, each in one place. They are the engine's to change:
 * `docs/metrics.md` and `crates/current-core/src/metrics/mod.rs` say what they are for.
 */

/** Above it a stance is support, below its negative it is oppose. */
export const STANCE_LIMIT = 0.2;
/** Segments with fewer people than this show counts instead of percentages. */
export const SMALL_SEGMENT = 10;
/** Under this spread of their first views, people began with almost the same one. */
export const NARROW_SPREAD = 0.15;

/** Where the words for agreement begin, from the lowest. */
export const agreementSteps = [
  { from: 0, word: "Divided" },
  { from: 0.4, word: "Mixed views" },
  { from: 0.6, word: "Broad agreement" },
  { from: 0.8, word: "Strong agreement" },
] as const;

/** What an answer to a post counts, in the scores that rank voices and posts. */
export const responseWeights = "A reply counts 2, an agreement 1 and a disagreement a half.";

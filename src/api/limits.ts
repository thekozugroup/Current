/**
 * The core's limits, which the interface shows before it asks. Each is here once, as `crates/current-core/src/limits.rs`
 * has it, and every range and hint on screen is made from it. `tests/.live/rules.test.tsx` holds them against the core.
 */
export const LIMITS = {
  /** Most entries of a list. */
  factors: 20,
  segments: 12,
  outcomes: 8,
  events: 20,
  options: 10,
  /** Most characters of a name. */
  spaceName: 80,
  simulationName: 120,
  /** Most characters of a text. */
  spaceDescription: 2000,
  /** Ranges, with the step of the number's buttons where it is not 1. */
  people: { min: 4, max: 200 },
  rounds: { min: 0, max: 20 },
  /** In percent. */
  share: { min: 0, max: 100 },
  /** In percent. */
  activeShare: { min: 10, max: 100, step: 5 },
  temperature: { min: 0, max: 2, step: 0.1 },
  concurrency: { min: 1, max: 32 },
  /** Any number of 32 bits. */
  seed: { min: 0, max: 4_294_967_295 },
  /** In seconds. */
  timeout: { min: 5, max: 1800, step: 5 },
} as const;

//! Most and least of what a setup may hold. Lengths are in characters.
//!
//! [`crate::Core`] refuses anything beyond these. Public, so that a caller can publish the
//! same numbers instead of copying them.

/// Question of a simulation.
pub const QUESTION: usize = 2_000;
/// Statement that support is measured against.
pub const STATEMENT: usize = 240;
/// Background. The prompts use less of it.
pub const BACKGROUND: usize = 200_000;
/// Notes of a space.
pub const DESCRIPTION: usize = 2_000;
/// Name of a space.
pub const SPACE_NAME: usize = 80;
/// Name of a simulation.
pub const SIMULATION_NAME: usize = 120;
/// Key a caller chooses to make a request repeatable.
pub const EXTERNAL_KEY: usize = 128;
/// Name of a model.
pub const MODEL: usize = 200;

/// Fewest people.
pub const MIN_PEOPLE: u32 = 4;
/// Most people.
pub const MAX_PEOPLE: u32 = 200;
/// Most rounds.
pub const ROUNDS: u32 = 20;
/// Highest temperature.
pub const TEMPERATURE: f64 = 2.0;
/// Most requests at once.
pub const CONCURRENCY: u32 = 32;
/// Smallest share of people active in a round.
pub const MIN_ACTIVE_SHARE: f64 = 0.1;

/// Most factors.
pub const FACTORS: usize = 20;
/// Name of a factor.
pub const FACTOR_NAME: usize = 120;
/// Value of a factor.
pub const FACTOR_VALUE: usize = 500;
/// Note of a factor.
pub const FACTOR_NOTE: usize = 1_000;

/// Most segments.
pub const SEGMENTS: usize = 12;
/// Name of a segment.
pub const SEGMENT_NAME: usize = 80;
/// Description of a segment.
pub const SEGMENT_DESCRIPTION: usize = 1_000;
/// Largest share of a segment.
pub const SHARE: f64 = 100.0;

/// Most outcomes.
pub const OUTCOMES: usize = 8;
/// Question of an outcome.
pub const OUTCOME_PROMPT: usize = 1_000;
/// Most options of a choice.
pub const OPTIONS: usize = 10;
/// Text of an option.
pub const OPTION: usize = 200;
/// Label at an end of a scale.
pub const LABEL: usize = 100;

/// Most events.
pub const EVENTS: usize = 20;
/// Text of an event.
pub const EVENT: usize = 2_000;

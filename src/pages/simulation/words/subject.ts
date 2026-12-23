/** What the results can be asked about, one for each widget. */
export type Subject =
  | "support" | "sentiment" | "agreement" | "changed" | "opinion" | "decisions" | "themes" | "tone"
  | "segments" | "voices" | "posts" | "activity" | "trust" | "report" | "run";

/** A subject, and for the decisions which outcome: its position, or `null` for all of them. */
export interface Topic {
  kind: Subject;
  outcome: number | null;
}

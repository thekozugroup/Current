//! The note above a comparison: what may be read from it, in sentences.

use crate::{
    metrics::types::{FactorDifference, FinalSource, Results, ShareDelta, SidePair},
    model::{Simulation, SimulationStatus},
};

/// What the note is made of.
pub(super) struct Findings<'a> {
    pub a: (&'a Simulation, &'a Results),
    pub b: (&'a Simulation, &'a Results),
    pub factors: &'a [FactorDifference],
    /// Nothing but the factors differs.
    pub same_otherwise: bool,
    pub unusable: SidePair,
    pub support: &'a ShareDelta,
    /// The difference in support cannot be called clear.
    pub doubted: bool,
    /// Which differences people without a clear answer could explain, as a sentence.
    pub doubts: Option<String>,
    pub chance_note: Option<&'a str>,
}

impl Findings<'_> {
    pub(super) fn note(&self) -> String {
        let sentences = [
            self.unusable().map(str::to_owned),
            Some(self.cause().to_owned()),
            self.sources(),
            self.doubts.clone(),
            self.unfinished().map(str::to_owned),
            self.chance_note.map(str::to_owned),
        ];
        let said: Vec<String> = sentences.into_iter().flatten().collect();
        said.join(" ")
    }

    fn unusable(&self) -> Option<&'static str> {
        match (self.unusable.a, self.unusable.b) {
            (false, false) => None,
            (true, true) => Some("Do not use this comparison: neither run’s result is usable."),
            (true, false) => {
                Some("Do not use this comparison: the first run’s result is not usable.")
            }
            (false, true) => {
                Some("Do not use this comparison: the second run’s result is not usable.")
            }
        }
    }

    /// What the difference can be put down to.
    fn cause(&self) -> &'static str {
        if !self.same_otherwise {
            return "More than the factors differ, so the factors alone do not explain the difference.";
        }
        match self.factors {
            [] => self.same_setup(),
            [_] => self.one_factor(),
            _ => "Several factors differ. Change one at a time to see what each does.",
        }
    }

    fn same_setup(&self) -> &'static str {
        let seed = self.a.0.config.seed;
        let polls = [self.a, self.b]
            .iter()
            .all(|(_, results)| results.final_source == FinalSource::Poll);
        if !polls || self.finished() != [true, true] {
            "The setups are the same, but these are not the final polls of two completed runs, so the difference does not show how much results vary between runs."
        } else if seed.is_some() && seed == self.b.0.config.seed {
            "The setups and seeds are the same, so any difference shows how much results vary with the same mix of people. With another seed they can vary more."
        } else {
            "The setups are the same, so any difference shows how much results vary between runs."
        }
    }

    fn one_factor(&self) -> &'static str {
        let support = self.support;
        if self.a.1.final_source != self.b.1.final_source {
            "One factor differs, but the two sides were measured at different points, so the difference cannot be put down to it."
        } else if support.a.total == 0 && support.b.total == 0 {
            "One factor differs, but no one took a clear position on either side, so support cannot be compared."
        } else if support.delta.is_none() {
            "One factor differs, but no one took a clear position on one side, so support cannot be compared."
        } else if self.doubted {
            "One factor differs, but the difference in support cannot be called clear."
        } else if support.clear {
            "One factor differs, and the difference in support is larger than chance among these people would explain."
        } else {
            "One factor differs, and the difference in support is small enough to be chance."
        }
    }

    /// Where the numbers come from, unless both are from the final poll.
    fn sources(&self) -> Option<String> {
        let (first, second) = (self.a.1.final_source, self.b.1.final_source);
        if first != second {
            Some(format!(
                "The first run’s numbers come from {}, the second run’s from {}.",
                measured(first),
                measured(second)
            ))
        } else if first != FinalSource::Poll {
            Some(format!("Both runs’ numbers come from {}.", measured(first)))
        } else {
            None
        }
    }

    fn unfinished(&self) -> Option<&'static str> {
        match self.finished() {
            [true, true] => None,
            [false, false] => Some("Neither run was completed."),
            [true, false] => Some("The second run was not completed."),
            [false, true] => Some("The first run was not completed."),
        }
    }

    fn finished(&self) -> [bool; 2] {
        [self.a, self.b].map(|(_, results)| results.status == SimulationStatus::Completed)
    }
}

/// What the final numbers of a run are.
fn measured(source: FinalSource) -> &'static str {
    match source {
        FinalSource::Poll => "its final poll",
        FinalSource::LastRound => "the last round of discussion",
        FinalSource::Baseline => "the first answers",
    }
}

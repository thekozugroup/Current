//! Small helpers shared across modules: ids, time, text and a seeded generator.

use chrono::{DateTime, SecondsFormat, Utc};

/// A new random record id.
pub(crate) fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// The current time as an RFC 3339 UTC string.
pub(crate) fn now() -> String {
    format_time(Utc::now())
}

/// Formats a time the way it is stored.
pub(crate) fn format_time(time: DateTime<Utc>) -> String {
    time.to_rfc3339_opts(SecondsFormat::Millis, true)
}

/// Shortens text to at most `max` characters, at a word boundary where possible.
pub(crate) fn clip(text: &str, max: usize) -> String {
    let text = text.trim();
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let head: String = text.chars().take(max.saturating_sub(1)).collect();
    let cut = head
        .rfind(char::is_whitespace)
        .filter(|at| *at * 2 > head.len())
        .unwrap_or(head.len());
    format!(
        "{}…",
        head[..cut].trim_end_matches([' ', ',', ';', ':', '.'])
    )
}

/// Collapses runs of whitespace so text fits on one prompt line.
pub(crate) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Rounds to `places` decimals, and never returns negative zero.
pub(crate) fn round_to(value: f64, places: i32) -> f64 {
    let factor = 10f64.powi(places);
    let rounded = (value * factor).round() / factor;
    if rounded == 0.0 { 0.0 } else { rounded }
}

/// SplitMix64. Written out here so a seed gives the same run on every platform and
/// in every future version, which library generators do not promise.
#[derive(Debug, Clone)]
pub(crate) struct Rng(u64);

impl Rng {
    /// Generator for one purpose. Different `stream` parts give independent sequences,
    /// so a decision never depends on the order concurrent calls finish in.
    pub(crate) fn new(seed: u64, stream: &[u64]) -> Self {
        let mut rng = Self(seed ^ 0x9E37_79B9_7F4A_7C15);
        for part in stream {
            let mixed = rng.next_u64() ^ part.wrapping_mul(0xBF58_476D_1CE4_E5B9);
            rng = Self(mixed);
        }
        rng
    }

    /// Generator seeded from the operating system's randomness, for jitter.
    pub(crate) fn from_entropy() -> Self {
        Self(uuid::Uuid::new_v4().as_u64_pair().0)
    }

    pub(crate) fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `0.0..1.0`.
    pub(crate) fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Uniform integer in `0..bound`. Returns 0 when `bound` is 0.
    pub(crate) fn below(&mut self, bound: usize) -> usize {
        if bound == 0 {
            0
        } else {
            (self.unit() * bound as f64) as usize
        }
    }

    /// Fisher-Yates shuffle.
    pub(crate) fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            items.swap(i, self.below(i + 1));
        }
    }

    /// Picks an index with probability proportional to its weight.
    pub(crate) fn weighted(&mut self, weights: &[f64]) -> Option<usize> {
        let total: f64 = weights.iter().sum();
        if total <= 0.0 {
            return None;
        }
        let mut target = self.unit() * total;
        let mut last = None;
        for (index, weight) in weights.iter().enumerate() {
            if *weight <= 0.0 {
                continue;
            }
            last = Some(index);
            if target < *weight {
                break;
            }
            target -= weight;
        }
        last
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_gives_the_same_sequence() {
        let draw = |seed, stream: &[u64]| {
            let mut rng = Rng::new(seed, stream);
            (0..5).map(|_| rng.next_u64()).collect::<Vec<_>>()
        };
        assert_eq!(draw(7, &[1, 2]), draw(7, &[1, 2]));
        assert_ne!(draw(7, &[1, 2]), draw(7, &[2, 1]));
        assert_ne!(draw(7, &[1]), draw(8, &[1]));
    }

    #[test]
    fn weighted_never_picks_a_zero_weight() {
        let mut rng = Rng::new(1, &[]);
        for _ in 0..500 {
            assert_eq!(rng.weighted(&[0.0, 1.0, 0.0]), Some(1));
        }
        assert_eq!(rng.weighted(&[0.0]), None);
    }

    #[test]
    fn clip_counts_characters_not_bytes() {
        assert_eq!(clip("éééé", 4), "éééé");
        assert_eq!(clip("one two three four", 12), "one two…");
        assert_eq!(clip("éééééééé", 4), "ééé…");
    }
}

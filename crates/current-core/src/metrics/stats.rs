//! The arithmetic behind the metrics.

use std::collections::{HashMap, HashSet};

use super::types::Share;
use crate::util::round_to;

/// 97.5th percentile of the normal distribution, for 95% intervals.
pub(super) const Z: f64 = 1.96;

/// Mean, or 0 for no values.
pub(super) fn mean(values: impl Iterator<Item = f64>) -> f64 {
    let (sum, n) = values.fold((0.0, 0u32), |(sum, n), value| (sum + value, n + 1));
    if n == 0 { 0.0 } else { sum / f64::from(n) }
}

/// Population standard deviation, or 0 for no values.
pub(super) fn stdev(values: impl Iterator<Item = f64> + Clone) -> f64 {
    let average = mean(values.clone());
    mean(values.map(|value| (value - average).powi(2))).sqrt()
}

pub(super) fn median(values: &[f64]) -> Option<f64> {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let middle = sorted.len() / 2;
    let upper = *sorted.get(middle)?;
    Some(if sorted.len() % 2 == 1 {
        upper
    } else {
        round_to((sorted[middle - 1] + upper) / 2.0, 4)
    })
}

/// A share with its Wilson score interval.
pub(super) fn share(count: usize, total: usize) -> Share {
    if total == 0 {
        return Share::default();
    }
    let n = total as f64;
    let p = count as f64 / n;
    let z2 = Z * Z;
    let centre = p + z2 / (2.0 * n);
    let margin = Z * (p * (1.0 - p) / n + z2 / (4.0 * n * n)).sqrt();
    let scale = 1.0 + z2 / n;
    Share {
        count: super::count(count),
        total: super::count(total),
        share: round_to(p, 4),
        low: round_to(((centre - margin) / scale).max(0.0), 4),
        high: round_to(((centre + margin) / scale).min(1.0), 4),
    }
}

/// Share of texts that nearly repeat an earlier one: word trigrams with a Jaccard
/// similarity of at least 0.6.
pub(super) fn repeated_share<'a>(texts: impl Iterator<Item = &'a str>) -> f64 {
    let mut sizes: Vec<usize> = Vec::new();
    // Which earlier texts contain a trigram. Avoids comparing every pair.
    let mut seen: HashMap<String, Vec<usize>> = HashMap::new();
    let mut repeated = 0;
    for (index, text) in texts.enumerate() {
        let grams = trigrams(text);
        let mut overlap: HashMap<usize, usize> = HashMap::new();
        for gram in &grams {
            for earlier in seen.get(gram).into_iter().flatten() {
                *overlap.entry(*earlier).or_default() += 1;
            }
        }
        let is_repeat = overlap.iter().any(|(earlier, shared)| {
            let union = sizes[*earlier] + grams.len() - shared;
            *shared as f64 / union as f64 >= 0.6
        });
        repeated += usize::from(is_repeat);
        sizes.push(grams.len());
        for gram in grams {
            seen.entry(gram).or_default().push(index);
        }
    }
    if sizes.is_empty() {
        0.0
    } else {
        repeated as f64 / sizes.len() as f64
    }
}

fn trigrams(text: &str) -> HashSet<String> {
    let words: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    if words.is_empty() {
        HashSet::new()
    } else if words.len() < 3 {
        HashSet::from([words.join(" ")])
    } else {
        words.windows(3).map(|w| w.join(" ")).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wilson_interval_matches_known_values() {
        // The research brief: about 19 points either way at one half for n = 24.
        let half = share(12, 24);
        assert!((half.high - 0.5 - 0.186).abs() < 0.002, "{half:?}");
        assert!((half.low + half.high - 1.0).abs() < 1e-9);
        let none = share(0, 10);
        assert_eq!((none.share, none.low), (0.0, 0.0));
        assert!((none.high - 0.2775).abs() < 0.001);
        assert_eq!(share(1, 1).high, 1.0);
        assert_eq!(share(0, 0), Share::default());
    }

    #[test]
    fn spread_and_middle() {
        assert_eq!(stdev([1.0, -1.0].into_iter()), 1.0);
        assert_eq!(stdev(std::iter::empty()), 0.0);
        assert_eq!(median(&[3.0, 1.0, 2.0]), Some(2.0));
        assert_eq!(median(&[4.0, 1.0, 2.0, 3.0]), Some(2.5));
        assert_eq!(median(&[]), None);
    }

    #[test]
    fn repeats_are_found_whatever_the_punctuation() {
        let texts = [
            "I think the new price is far too high for what we get.",
            "I think the new price is far too high for what we get!!",
            "Honestly the quality went up, so paying more seems fair.",
            "",
        ];
        assert_eq!(repeated_share(texts.into_iter()), 0.25);
        assert_eq!(repeated_share(["Too much", "too much"].into_iter()), 0.5);
        assert_eq!(repeated_share(std::iter::empty()), 0.0);
    }
}

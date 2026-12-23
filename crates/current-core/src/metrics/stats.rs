//! The arithmetic behind the metrics.

use std::collections::{HashMap, HashSet};

use super::types::Share;
use crate::util::round_to;

/// 97.5th percentile of the normal distribution, for 95% intervals.
pub(super) const Z: f64 = 1.959_964;

/// Mean. `None` for no values, which is not the same as a mean of 0.
pub(super) fn mean(values: impl Iterator<Item = f64>) -> Option<f64> {
    let (sum, n) = values.fold((0.0, 0u32), |(sum, n), value| (sum + value, n + 1));
    (n > 0).then(|| sum / f64::from(n))
}

/// Population standard deviation, or 0 for no values.
pub(super) fn stdev(values: impl Iterator<Item = f64> + Clone) -> f64 {
    let Some(average) = mean(values.clone()) else {
        return 0.0;
    };
    mean(values.map(|value| (value - average).powi(2))).map_or(0.0, f64::sqrt)
}

pub(super) fn median(values: &[f64]) -> Option<f64> {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let middle = sorted.len() / 2;
    let upper = *sorted.get(middle)?;
    let lower = middle.checked_sub(1).and_then(|at| sorted.get(at));
    Some(match lower {
        Some(lower) if sorted.len().is_multiple_of(2) => round_to((lower + upper) / 2.0, 4),
        _ => upper,
    })
}

/// Wilson score interval of `count` out of `total`, unrounded.
pub(super) fn wilson(count: f64, n: f64) -> (f64, f64) {
    if n <= 0.0 {
        return (0.0, 1.0);
    }
    let p = count / n;
    let z2 = Z * Z;
    let centre = p + z2 / (2.0 * n);
    let margin = Z * (p * (1.0 - p) / n + z2 / (4.0 * n * n)).sqrt();
    let scale = 1.0 + z2 / n;
    (
        ((centre - margin) / scale).max(0.0),
        ((centre + margin) / scale).min(1.0),
    )
}

/// 95% interval of the difference `a - b`, given as count and total: Newcombe's hybrid
/// score interval, method 10 in Newcombe (1998), Statistics in Medicine 17, 873-890. It
/// holds for small groups and for shares near 0 and 1, where the simple interval is far
/// too narrow.
pub(super) fn newcombe(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    if a.1 <= 0.0 || b.1 <= 0.0 {
        return (-1.0, 1.0);
    }
    let (p1, p2) = (a.0 / a.1, b.0 / b.1);
    let ((l1, u1), (l2, u2)) = (wilson(a.0, a.1), wilson(b.0, b.1));
    let difference = p1 - p2;
    (
        (difference - (p1 - l1).hypot(u2 - p2)).max(-1.0),
        (difference + (u1 - p1).hypot(p2 - l2)).min(1.0),
    )
}

/// A share with its Wilson score interval.
pub(super) fn share(count: usize, total: usize) -> Share {
    if total == 0 {
        return Share::default();
    }
    let (low, high) = wilson(count as f64, total as f64);
    Share {
        count: super::count(count),
        total: super::count(total),
        share: round_to(count as f64 / total as f64, 4),
        low: round_to(low, 4),
        high: round_to(high, 4),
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
    fn difference_interval_matches_published_and_independent_values() {
        // The first three are the worked examples (a), (d) and (g) of Newcombe (1998),
        // table II, method 10. The rest were computed separately from the formula.
        for (a, b, low, high) in [
            ((56, 70), (48, 80), 0.0524, 0.3339),
            ((5, 56), (0, 29), -0.0381, 0.1926),
            ((10, 10), (0, 20), 0.6791, 1.0),
            ((9, 10), (3, 10), 0.1705, 0.8090),
            ((6, 7), (2, 7), 0.0582, 0.8062),
            ((0, 10), (0, 20), -0.1611, 0.2775),
            ((0, 10), (0, 10), -0.2775, 0.2775),
            ((10, 10), (0, 10), 0.6075, 1.0),
            ((18, 24), (12, 24), -0.0222, 0.4767),
            ((4, 4), (2, 4), -0.1021, 0.85),
        ] {
            let pair = |(count, total): (i32, i32)| (f64::from(count), f64::from(total));
            let got = newcombe(pair(a), pair(b));
            assert!(
                (got.0 - low).abs() < 1e-4 && (got.1 - high).abs() < 1e-4,
                "{a:?} - {b:?}: {got:?}"
            );
            // The other way round is the mirror image.
            let mirrored = newcombe(pair(b), pair(a));
            assert!((mirrored.0 + got.1).abs() < 1e-12 && (mirrored.1 + got.0).abs() < 1e-12);
        }
        assert_eq!(newcombe((0.0, 0.0), (1.0, 2.0)), (-1.0, 1.0));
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

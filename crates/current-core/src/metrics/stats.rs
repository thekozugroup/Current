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

/// Population standard deviation. `None` for no values.
pub(super) fn stdev(values: impl Iterator<Item = f64> + Clone) -> Option<f64> {
    let average = mean(values.clone())?;
    mean(values.map(|value| (value - average).powi(2))).map(f64::sqrt)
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
    let p = count / n;
    Mean {
        mean: p,
        variance: p * (1.0 - p),
        n,
    }
    .interval()
}

/// A mean of values between 0 and 1.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Mean {
    pub mean: f64,
    pub variance: f64,
    pub n: f64,
}

impl Mean {
    /// Wilson's interval with the variance of the values in the place of `p(1 - p)`. For
    /// values that are all 0 or 1 it is Wilson's own. Like that one it has a width also when
    /// everyone gives the same answer.
    fn interval(&self) -> (f64, f64) {
        if self.n > 0.0 {
            score_interval(self.mean, self.variance, self.n)
        } else {
            (0.0, 1.0)
        }
    }

    /// 95% interval of `self - other`, see [`newcombe`].
    pub(super) fn minus(&self, other: &Self) -> (f64, f64) {
        if self.n <= 0.0 || other.n <= 0.0 {
            return (-1.0, 1.0);
        }
        let (p1, p2) = (self.mean, other.mean);
        let ((l1, u1), (l2, u2)) = (self.interval(), other.interval());
        let difference = p1 - p2;
        (
            (difference - (p1 - l1).hypot(u2 - p2)).max(-1.0),
            (difference + (u1 - p1).hypot(p2 - l2)).min(1.0),
        )
    }
}

/// Which way people moved, from one difference for each person: 1 or -1 when more of those who
/// moved went one way than a fair coin would explain (an exact two-sided sign test at 5%),
/// otherwise 0. Answers that only vary go both ways alike, so this is what is left beyond them.
pub(super) fn direction(moves: &[f64]) -> i8 {
    let count = |way: f64| moves.iter().filter(|by| **by * way > 1e-9).count();
    let (up, down) = (count(1.0), count(-1.0));
    let (few, all) = (up.min(down), (up + down) as f64);
    // The chance of at most `few` heads in `all` throws. In logarithms, because the first
    // terms are too small to store when many people moved.
    let mut term = -all * std::f64::consts::LN_2;
    let mut chance = 0.0;
    for heads in 0..=few {
        chance += term.exp();
        term += ((all - heads as f64) / (heads as f64 + 1.0)).ln();
    }
    if 2.0 * chance < 0.05 {
        if up > down { 1 } else { -1 }
    } else {
        0
    }
}

fn score_interval(p: f64, variance: f64, n: f64) -> (f64, f64) {
    let z2 = Z * Z;
    let centre = p + z2 / (2.0 * n);
    let margin = Z * (variance / n + z2 / (4.0 * n * n)).sqrt();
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
    let side = |(count, n): (f64, f64)| {
        let p = if n > 0.0 { count / n } else { 0.0 };
        Mean {
            mean: p,
            variance: p * (1.0 - p),
            n,
        }
    };
    side(a).minus(&side(b))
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

/// A mean rounded for showing. `None` when there is nothing to average.
pub(super) fn average(values: impl Iterator<Item = f64>, places: i32) -> Option<f64> {
    mean(values).map(|mean| round_to(mean, places))
}

pub(super) fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

pub(super) fn ratio(part: u32, whole: u32) -> f64 {
    if whole == 0 {
        0.0
    } else {
        round_to(f64::from(part) / f64::from(whole), 4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::Rng;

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

    fn mean_of(values: &[f64]) -> Mean {
        Mean {
            mean: mean(values.iter().copied()).unwrap(),
            variance: stdev(values.iter().copied()).unwrap().powi(2),
            n: values.len() as f64,
        }
    }

    /// For answers of 0 and 1 the interval of a mean is that of a share.
    #[test]
    fn a_mean_has_the_interval_of_a_share() {
        for (count, n) in [(0, 4), (3, 10), (12, 24), (24, 24)] {
            let values: Vec<f64> = (0..n).map(|i| f64::from(u8::from(i < count))).collect();
            let (low, high) = mean_of(&values).interval();
            let known = share(count, n);
            assert!((low - known.low).abs() < 1e-4 && (high - known.high).abs() < 1e-4);
        }
    }

    /// Without any real difference, few intervals leave out 0, whatever the size and the
    /// shape of the answers.
    #[test]
    fn a_difference_of_means_is_rarely_clear_by_chance() {
        const RUNS: usize = 4_000;
        let mut rng = Rng::new(5, &[1]);
        // On a scale from 0 to 10: any answer, mostly the middle, mostly an end.
        let shapes: [&[f64]; 3] = [
            &[0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0],
            &[0.4, 0.5, 0.5, 0.5, 0.6, 0.6, 0.9],
            &[0.0, 0.0, 0.0, 0.0, 0.0, 0.1, 0.2, 1.0],
        ];
        for shape in shapes {
            for n in [4, 8, 24, 100] {
                let mut draw =
                    || -> Vec<f64> { (0..n).map(|_| rng.pick(shape).unwrap()).collect() };
                let (mut apart, mut moved) = (0, 0);
                for _ in 0..RUNS {
                    let (a, b) = (draw(), draw());
                    let (low, high) = mean_of(&a).minus(&mean_of(&b));
                    apart += usize::from(low > 0.0 || high < 0.0);
                    let moves: Vec<f64> = a.iter().zip(&b).map(|(a, b)| a - b).collect();
                    moved += usize::from(direction(&moves) != 0);
                }
                for wrong in [apart, moved] {
                    let rate = wrong as f64 / RUNS as f64;
                    assert!(rate < 0.07, "{shape:?} with {n}: {rate}");
                }
            }
        }
    }

    #[test]
    fn a_direction_needs_more_than_answers_that_vary() {
        let moves = |up: usize, down: usize, still: usize| {
            let mut all = vec![1.0; up];
            all.extend(vec![-1.0; down]);
            all.extend(vec![0.0; still]);
            direction(&all)
        };
        assert_eq!(moves(0, 0, 0), 0);
        assert_eq!(moves(0, 0, 24), 0);
        assert_eq!(moves(1, 0, 3), 0);
        assert_eq!(moves(7, 6, 11), 0);
        assert_eq!(moves(10, 1, 13), 1);
        assert_eq!(moves(1, 10, 13), -1);
        // The last ones that are not enough, and the first that are.
        assert_eq!((moves(5, 0, 23), moves(6, 0, 22)), (0, 1));
        assert_eq!((moves(7, 1, 20), moves(8, 1, 19)), (0, 1));
        assert_eq!((moves(531, 469, 0), moves(532, 468, 0)), (0, 1));
        // It is about how many moved, not how far.
        assert_eq!(direction(&[0.05; 24]), 1);
    }

    #[test]
    fn spread_and_middle() {
        assert_eq!(stdev([1.0, -1.0].into_iter()), Some(1.0));
        assert_eq!(stdev(std::iter::empty()), None);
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

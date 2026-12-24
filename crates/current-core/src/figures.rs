//! Numbers as people read them. The app, the export and the MCP server round the same way:
//! a half goes away from zero.

/// `0.417` as `42%`.
pub fn percent(share: f64) -> String {
    format!("{}%", fixed(share * 100.0, 0))
}

/// A difference between two shares in whole points: `+14 points`.
pub fn points(delta: f64) -> String {
    signed(delta * 100.0, 0) + POINTS
}

const POINTS: &str = " points";

/// Whether [`points`] would read as 0.
pub fn no_points(delta: f64) -> bool {
    is_nothing(delta * 100.0, 0)
}

/// [`difference`] between two shares.
pub fn points_difference(delta: f64, clear: bool) -> String {
    difference(delta * 100.0, 0, clear, POINTS)
}

/// [`interval`] of a difference between two shares.
pub fn points_interval(low: f64, high: f64, clear: bool) -> String {
    interval(low * 100.0, high * 100.0, 0, clear, POINTS)
}

/// Whether an interval says that a difference is more than chance.
pub fn leaves_out_zero(low: f64, high: f64) -> bool {
    low > 0.0 || high < 0.0
}

/// A number with this many decimals.
pub fn fixed(value: f64, decimals: u32) -> String {
    let value = rounded(value, decimals);
    let decimals = decimals as usize;
    format!("{value:.decimals$}")
}

/// The same with its sign.
pub fn signed(value: f64, decimals: u32) -> String {
    let value = rounded(value, decimals);
    let decimals = decimals as usize;
    format!("{value:+.decimals$}")
}

/// How many more decimals a number of a clear difference gets at most, as in the app.
const FINER: u32 = 2;

/// A number of a difference with its sign, or `None` when it reads as 0. One that is `clear` is
/// not 0, so it gets more decimals before that.
fn unless_nothing(value: f64, decimals: u32, clear: bool) -> Option<String> {
    let most = decimals + if clear { FINER } else { 0 };
    let shown = (decimals..=most).find(|decimals| !is_nothing(value, *decimals))?;
    Some(signed(value, shown))
}

/// A difference with its sign and unit. One that is `clear` does not read as 0.
pub fn difference(value: f64, decimals: u32, clear: bool, unit: &str) -> String {
    let shown = unless_nothing(value, decimals, clear);
    shown.unwrap_or_else(|| signed(0.0, decimals)) + unit
}

/// Both ends of its interval. A clear one leaves out 0, so an end that no decimal tells from 0
/// is said in words.
pub fn interval(low: f64, high: f64, decimals: u32, clear: bool, unit: &str) -> String {
    let end = |value, beside: &str| match unless_nothing(value, decimals, clear) {
        Some(shown) => shown + unit,
        None if clear => beside.to_owned(),
        None => signed(0.0, decimals) + unit,
    };
    format!("{} to {}", end(low, "above 0"), end(high, "below 0"))
}

/// Whether a number with this many decimals reads as 0.
pub fn is_nothing(value: f64, decimals: u32) -> bool {
    rounded(value, decimals) == 0.0
}

/// Whether two numbers with this many decimals read the same.
pub fn read_alike(a: f64, b: f64, decimals: u32) -> bool {
    is_nothing(rounded(a, decimals) - rounded(b, decimals), decimals)
}

/// The interface's `roundHalfAway` is the same.
fn rounded(value: f64, decimals: u32) -> f64 {
    let factor = 10f64.powi(decimals.cast_signed());
    let scaled = value * factor;
    // 0.575 * 100 is 57.49999999999999, and still a half.
    let rounded = (scaled.abs() + 1e-9).round().copysign(scaled) / factor;
    // Never a zero with a minus.
    rounded + 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// “+0 points to +24 points” would contradict a difference that is called clear.
    #[test]
    fn a_clear_difference_does_not_read_as_none() {
        let shown = |low, high, clear| points_interval(low / 100.0, high / 100.0, clear);
        assert_eq!(shown(0.3, 24.0, true), "+0.3 points to +24 points");
        assert_eq!(shown(-24.0, -0.04, true), "-24 points to -0.04 points");
        assert_eq!(shown(0.004, 24.0, true), "above 0 to +24 points");
        assert_eq!(shown(-24.0, -0.004, true), "-24 points to below 0");
        assert_eq!(shown(0.3, 24.0, false), "+0 points to +24 points");
        assert_eq!(interval(0.004, 1.5, 2, true, ""), "+0.004 to +1.50");
        assert_eq!(points_difference(0.003, true), "+0.3 points");
        assert_eq!(points_difference(-0.003, false), "+0 points");
    }

    /// The interface's tests have the same cases.
    #[test]
    fn a_half_goes_away_from_zero() {
        for (part, of, shown) in [
            (1.0, 8.0, "13%"),
            (3.0, 8.0, "38%"),
            (5.0, 8.0, "63%"),
            // Halves that binary holds as a little less.
            (23.0, 40.0, "58%"),
            (29.0, 200.0, "15%"),
            (57.0, 200.0, "29%"),
            (115.0, 200.0, "58%"),
        ] {
            assert_eq!(percent(part / of), shown, "{part} of {of}");
        }
        assert_eq!(percent(0.1249), "12%");
        assert_eq!(points(-0.125), "-13 points");
        assert_eq!(points(0.125), "+13 points");
        assert_eq!(points(-0.004), "+0 points");
        assert_eq!(signed(0.125, 2), "+0.13");
        assert_eq!(signed(-0.125, 2), "-0.13");
        assert_eq!(fixed(0.125, 2), "0.13");
        assert_eq!(signed(0.25, 1), "+0.3");
        for (value, decimals, nothing) in [(-0.4, 0, true), (0.5, 0, false), (-0.04, 1, true)] {
            assert_eq!(is_nothing(value, decimals), nothing, "{value}");
        }
        assert!(no_points(-0.004) && !no_points(0.005));
        // Not whether their difference would.
        assert!(read_alike(0.116, 0.124, 2) && !read_alike(0.124, 0.126, 2));
        assert!(read_alike(-0.001, 0.001, 2));
    }
}

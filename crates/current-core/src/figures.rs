//! Numbers as people read them. The app, the export and the MCP server round the same way:
//! a half goes away from zero.

/// `0.417` as `42%`.
pub fn percent(share: f64) -> String {
    format!("{}%", fixed(share * 100.0, 0))
}

/// A difference between two shares in whole points: `+14 points`.
pub fn points(delta: f64) -> String {
    format!("{} points", signed(delta * 100.0, 0))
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
    }
}

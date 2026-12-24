//! Numbers of a result as an agent gets them: with who is behind them, whether that leaves
//! them in doubt, and whether a change is more than noise.

use current_core::{
    self as core, Share,
    words::{counts, is_nothing, no_points, points},
};

pub(super) use core::words::doubt;
pub(crate) use core::words::percent;

use crate::output;

/// A mean with its sign.
pub(super) fn signed(value: Option<f64>) -> String {
    value.map_or_else(
        || "no data".to_owned(),
        |value| core::words::signed(value, 2),
    )
}

/// A change since the first answers on a scale, and whether it says anything.
pub(super) fn moved(change: f64, decimals: u32, since: &str, beyond_noise: Option<bool>) -> String {
    let nothing = is_nothing(change, decimals);
    in_words(
        nothing,
        &core::words::signed(change, decimals),
        since,
        beyond_noise,
    )
}

/// The same for a change of a share.
pub(super) fn moved_points(delta: f64, since: &str, beyond_noise: Option<bool>) -> String {
    in_words(no_points(delta), &points(delta), since, beyond_noise)
}

fn in_words(nothing: bool, amount: &str, since: &str, beyond_noise: Option<bool>) -> String {
    // What rounds to nothing is shown as nothing.
    if nothing {
        return format!("no change{since}");
    }
    let noise = match beyond_noise {
        Some(true) => "more than chance",
        Some(false) => "may be chance",
        None => "noise not measured",
    };
    format!("{amount}{since} ({noise})")
}

pub(super) const SINCE: &str = " from before discussion";

/// A share, whose number is null when there is no one it could be a share of.
pub(crate) fn share(share: &Share) -> output::Share {
    output::Share {
        count: share.count,
        total: share.total,
        share: share.known(),
        low: share.known().map(|_| share.low),
        high: share.known().map(|_| share.high),
    }
}

/// How many people were asked for something, and how many gave a clear answer.
pub(crate) fn responses(responses: &core::Responses) -> output::Responses {
    output::Responses {
        asked: responses.asked,
        clear: responses.clear,
        unclear: responses.unclear,
        no_reply: responses.no_reply,
        not_reached: responses.not_reached,
        in_doubt: responses.in_doubt,
    }
}

/// Who is behind a result, in words.
pub(super) fn people(responses: &output::Responses) -> String {
    counts(&core::Responses {
        asked: responses.asked,
        clear: responses.clear,
        unclear: responses.unclear,
        no_reply: responses.no_reply,
        not_reached: responses.not_reached,
        in_doubt: responses.in_doubt,
    })
}

/// Who is behind a result, only when that is not everyone.
pub(super) fn missing(responses: &output::Responses) -> String {
    if responses.clear == responses.asked + responses.not_reached {
        return String::new();
    }
    format!(" People: {}.", people(responses))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_answers_are_said_and_not_shown_as_a_share() {
        let none = Share::default();
        assert_eq!(core::words::share(&none), "no answers");
        assert_eq!(share(&none).share, None);
        let people = core::Responses {
            asked: 24,
            clear: 13,
            unclear: 9,
            no_reply: 2,
            not_reached: 0,
            in_doubt: true,
        };
        assert_eq!(
            super::people(&responses(&people)),
            "24 asked, 13 clear, 9 unclear, 2 without a reply, so the result is in doubt"
        );
        let stopped = core::Responses {
            clear: 5,
            unclear: 0,
            no_reply: 0,
            asked: 5,
            not_reached: 3,
            in_doubt: true,
        };
        let behind = " People: 5 asked, 5 clear, 0 unclear, 0 without a reply, 3 not asked before the run ended, so the result is in doubt.";
        assert_eq!(missing(&responses(&stopped)), behind);
        let all = core::Responses {
            not_reached: 0,
            in_doubt: false,
            ..stopped
        };
        assert_eq!(missing(&responses(&all)), "");
    }

    /// As in the app and in the export.
    #[test]
    fn a_half_goes_away_from_zero() {
        assert_eq!([0.125, 0.575].map(percent), ["13%", "58%"]);
        assert_eq!(points(-0.125), "-13 points");
        assert_eq!(signed(Some(0.125)), "+0.13");
    }

    /// A change is called no more than it is.
    #[test]
    fn a_change_says_whether_it_is_more_than_noise() {
        let change = |delta, beyond| moved_points(delta, SINCE, beyond);
        let since = "+14 points from before discussion";
        assert_eq!(
            change(0.14, Some(true)),
            format!("{since} (more than chance)")
        );
        assert_eq!(
            change(0.14, Some(false)),
            format!("{since} (may be chance)")
        );
        assert_eq!(change(0.14, None), format!("{since} (noise not measured)"));
        for nothing in [0.0, 0.004, -0.004] {
            assert_eq!(
                change(nothing, Some(false)),
                "no change from before discussion"
            );
        }
        assert_eq!(moved(-0.04, 1, "", Some(false)), "no change");
        assert_eq!(moved(-0.05, 2, "", None), "-0.05 (noise not measured)");
    }
}

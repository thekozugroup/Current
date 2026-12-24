//! What the Markdown export says about numbers that rest on few answers.

use super::*;

fn export(results: &Results) -> String {
    crate::report::export::markdown(&crate::model::nothing_in_it(), results)
}

/// Four people in two segments. The last one, in the second segment, says nothing clear at the
/// end.
fn one_unclear() -> RunData {
    let mut d = with_outcomes();
    for s in d.states.iter_mut().filter(|s| s.agent_id == "a3") {
        if s.stage == Stage::Final {
            (s.stance, s.sentiment, s.confidence) = (None, None, None);
            s.answers.clear();
            s.unclear = ["stance", "sentiment", "confidence", "buy", "trust"]
                .map(str::to_owned)
                .to_vec();
        }
    }
    d.themes = ["t", "u"]
        .map(|id| Theme {
            id: id.into(),
            title: id.to_uppercase(),
            summary: String::new(),
        })
        .to_vec();
    d.posts = vec![
        post("p0", 0, 1, None, Some("t")),
        post("p3", 3, 1, None, Some("u")),
    ];
    d
}

#[test]
fn a_number_in_doubt_is_marked_where_it_stands() {
    let mut d = one_unclear();
    // Of the two people behind the second theme, one is clear.
    d.posts.push(post("p2", 2, 1, None, Some("u")));
    let text = export(&run(&d));
    for line in [
        "| Support | 3 of 3 (100%) (in doubt) | 44% to 100% |",
        "| Sentiment | Very positive (1.00) (in doubt) | |",
        "| Sentiment: negative | 0 of 3 (0%) (in doubt) | 0% to 56% |",
        "| Agreement | Strong agreement (1.00) (in doubt) | |",
        "| Polarization | Low (0.00) (in doubt) | |",
        "| Minds changed | 3 of 3 (100%) (in doubt) | 44% to 100% |",
        "Sentiment: 4 asked, 3 clear, 1 unclear, 0 without a reply, so the result is in doubt.",
        "| Start | 0% | 100% | 0% | 1.00 |  |",
        "| Final poll | 100% (in doubt) | 0% | 0% | 1.00 (in doubt) |  |",
        "Raised by 1 of 3 (33%) writers. Their mean stance is +1.00.",
        "Raised by 2 of 3 (67%) writers. Their mean stance is +1.00 (in doubt).",
        "| X | 2 | 2 of 2 | 1.00 | Yes |",
        "| Y | 2 | 1 of 1 (in doubt) | 1.00 (in doubt) | Yes (in doubt) |",
        "- Mean confidence 60% (in doubt)",
        "“In doubt” means that the people without a clear answer could change the number.",
    ] {
        assert!(text.contains(line), "{line}: {text}");
    }
    let clear = export(&run(&with_outcomes()));
    for mark in ["(in doubt)", "“In doubt”"] {
        assert!(!clear.contains(mark), "{clear}");
    }
}

/// The model that writes the report is told the same.
#[test]
fn the_report_is_written_from_marked_numbers() {
    let mut d = one_unclear();
    d.posts.push(post("p2", 2, 1, None, Some("u")));
    let text = crate::report::digest(&run(&d)).replace('"', "");
    for line in [
        "Mood: very positive (1.00 on a scale from -1 to 1) (in doubt). Agreement: strong agreement (in doubt). Two camps: low (in doubt).",
        "Changed position: 3 of 3 (in doubt).",
        "Group X: 2 of 2 support it, mood 1.00.",
        "Group Y: 1 of 1 support it (in doubt), mood 1.00 (in doubt).",
        "Topic T: raised by 1 of 3 writers, who lean +1.00.",
        "Topic U: raised by 2 of 3 writers, who lean +1.00 (in doubt).",
    ] {
        assert!(text.contains(line), "{line}: {text}");
    }
    let clear = crate::report::digest(&run(&with_outcomes()));
    assert!(!clear.contains("(in doubt)"), "{clear}");
}

/// A tie is one thing, and a question that nobody answered or was asked another.
#[test]
fn a_segment_has_no_clear_winner_only_after_a_tie() {
    let row = |d: &RunData, status| {
        let text = export(&compute("s", status, d).unwrap());
        let row = text.lines().find(|line| line.starts_with("| Y |"));
        row.expect(&text).rsplit("| ").next().unwrap().to_owned()
    };
    let mut d = with_outcomes();
    assert_eq!(row(&d, DONE), "No clear winner |");

    for s in d.states.iter_mut().filter(|s| s.stage == Stage::Final) {
        if s.agent_id == "a2" || s.agent_id == "a3" {
            s.answers.remove("buy");
            s.unclear = vec!["buy".into()];
        }
    }
    assert_eq!(row(&d, DONE), "no clear answers |");

    d.states.retain(|s| s.stage != Stage::Final);
    assert_eq!(row(&d, SimulationStatus::Cancelled), "No final poll |");

    // Without a choice question there is no such column.
    let mut d = with_outcomes();
    d.config.outcomes.remove(0);
    let text = export(&run(&d));
    assert!(
        text.contains("| Segment | People | Support | Sentiment |\n|---|---|---|---|\n"),
        "{text}"
    );
    assert!(!text.contains("Top choice"), "{text}");
}

/// Somebody can write “(in doubt)” as well. It explains no number here.
#[test]
fn only_a_mark_of_the_export_is_explained() {
    let results = run(&with_outcomes());
    let mut simulation = crate::model::nothing_in_it();
    simulation.config.question = "Is the date (in doubt)?".to_owned();
    let text = crate::report::export::markdown(&simulation, &results);
    assert!(text.contains("Is the date (in doubt)?"), "{text}");
    assert!(!text.contains("“In doubt” means"), "{text}");
}

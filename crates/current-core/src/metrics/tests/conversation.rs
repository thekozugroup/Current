//! Who spoke, about what, and who was heard.

use super::*;

#[test]
fn themes_count_people_not_posts() {
    let mut d = data(&[0.0; 4], &[1.0, -1.0, 0.0, 0.0]);
    d.themes = ["t1", "t2", "t3"]
        .map(|id| Theme {
            id: id.into(),
            title: id.into(),
            summary: String::new(),
        })
        .to_vec();
    d.posts = vec![
        post("p1", 0, 0, None, Some("t1")),
        post("p2", 0, 1, None, Some("t1")),
        post("p3", 0, 1, None, Some("t1")),
        post("p4", 1, 0, None, Some("t2")),
        post("p5", 2, 0, None, Some("t2")),
        post("p6", 3, 0, None, None),
    ];
    let themes = run(&d).themes;
    // The empty theme is left out and two people beat one person with three posts.
    let order: Vec<_> = themes.items.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(order, ["t2", "t1"]);
    assert_eq!(
        (themes.items[0].authors.count, themes.items[0].authors.total),
        (2, 4)
    );
    assert_eq!(
        (themes.items[0].lean, themes.items[1].lean),
        (Some(-0.5), Some(1.0))
    );
    assert_eq!(
        (themes.items[1].posts, themes.items[1].quotes.len()),
        (3, 1)
    );
    assert_eq!(themes.other_posts, Some(1));
}

#[test]
fn voices_ignore_engagement_with_oneself() {
    let mut d = data(&[1.0, -1.0, -1.0], &[1.0, -1.0, -1.0]);
    d.posts = vec![
        post("p1", 0, 0, None, None),
        post("p2", 1, 1, Some("p1"), None),
        post("p3", 0, 1, Some("p1"), None),
        post("p4", 1, 0, None, None),
    ];
    let react = |agent: usize, post: &str, kind| Reaction {
        agent_id: format!("a{agent}"),
        post_id: post.into(),
        round: 1,
        kind,
    };
    d.reactions = vec![
        react(2, "p1", ReactionKind::Disagree),
        react(2, "p4", ReactionKind::Agree),
        react(1, "p4", ReactionKind::Agree),
    ];
    let voices = run(&d).voices;
    assert_eq!(voices.top.len(), 2);
    assert_eq!(
        (voices.top[0].agent_id.as_str(), voices.top[0].score),
        ("a0", 2.5)
    );
    assert_eq!((voices.top[1].agrees, voices.top[1].score), (1, 1.0));
    // Agents 0 and 1 wrote during the rounds; one of them supports, a third overall does.
    let gap = voices.gap.unwrap();
    assert_eq!((gap.posters.count, gap.posters.total), (1, 2));
    assert_eq!(gap.gap, 0.1667);
}

#[test]
fn participation_leaves_out_people_who_were_offline() {
    let mut d = data(&[0.0; 4], &[0.0; 4]);
    let actions = [Action::Post, Action::Pass, Action::Idle, Action::Failed];
    for s in d.states.iter_mut().filter(|s| s.stage == Stage::Round) {
        let i: usize = s.agent_id[1..].parse().unwrap();
        s.action = actions[i];
    }
    let engagement = run(&d).engagement;
    let round = &engagement.rounds[0];
    assert_eq!((round.active, round.participants, round.posts), (3, 1, 1));
    assert_eq!(engagement.participation, Some(0.3333));
}

#[test]
fn the_conversation_during_rounds_decides_who_spoke() {
    // Everyone reacts at the start, only supporters go on writing.
    let mut d = data(&[1.0, 1.0, -1.0, -1.0], &[1.0, 1.0, -1.0, -1.0]);
    d.posts = (0..4)
        .map(|i| post(&format!("p{i}"), i, 0, None, None))
        .collect();
    assert_eq!(run(&d).voices.gap, None);
    d.posts.push(post("p9", 0, 1, None, None));
    let gap = run(&d).voices.gap.unwrap();
    assert_eq!((gap.posters.count, gap.posters.total, gap.gap), (1, 1, 0.5));
}

#[test]
fn a_round_without_anyone_online_has_no_participation() {
    let mut d = data(&[0.5; 3], &[0.5; 3]);
    for s in d.states.iter_mut().filter(|s| s.stage == Stage::Round) {
        s.action = Action::Idle;
    }
    let r = run(&d);
    assert_eq!(r.engagement.rounds[0].participation, None);
    assert_eq!(r.engagement.participation, None);
}

/// Ten people with a post each. `(post, replies, agrees, disagrees)` from people 10 and up.
fn responded(posts: &[(usize, usize, usize, usize)]) -> RunData {
    let people = 20;
    let mut d = data(&vec![0.0; people], &vec![0.0; people]);
    d.posts = (0..10)
        .map(|i| Post {
            seq: i + 1,
            ..post(&format!("p{i}"), i as usize, 0, None, None)
        })
        .collect();
    for &(to, replies, agrees, disagrees) in posts {
        let parent = format!("p{to}");
        for i in 0..replies {
            let id = format!("r{to}-{i}");
            d.posts.push(Post {
                seq: 100,
                ..post(&id, 10 + i, 1, Some(&parent), None)
            });
        }
        let kinds = [
            (agrees, ReactionKind::Agree),
            (disagrees, ReactionKind::Disagree),
        ];
        for (many, kind) in kinds {
            for i in 0..many {
                d.reactions.push(Reaction {
                    agent_id: format!("a{}", 10 + i),
                    post_id: parent.clone(),
                    round: 1,
                    kind,
                });
            }
        }
    }
    d
}

#[test]
fn voices_have_their_part_of_all_responses() {
    let all: Vec<_> = (0..10).map(|i| (i, 1, 0, 0)).collect();
    let voices = run(&responded(&all)).voices.top;
    assert_eq!(voices.len(), 8);
    // The two who are not listed count as well.
    assert!(voices.iter().all(|voice| voice.share == 0.1));
    let order: Vec<_> = voices.iter().map(|v| v.agent_id.as_str()).collect();
    assert_eq!(order, ["a0", "a1", "a2", "a3", "a4", "a5", "a6", "a7"]);

    let voices = run(&responded(&[(4, 1, 1, 0), (2, 0, 0, 2)])).voices.top;
    let shares: Vec<_> = voices.iter().map(|v| (v.score, v.share)).collect();
    assert_eq!(shares, [(3.0, 0.75), (1.0, 0.25)]);
    // People of one name keep their order.
    let mut d = responded(&all);
    for agent in &mut d.agents {
        agent.name = "Sam".into();
    }
    d.agents.reverse();
    assert_eq!(run(&d).voices.top[0].agent_id, "a0");
    assert!(run(&responded(&[])).voices.top.is_empty());
}

#[test]
fn notable_posts_have_a_reason_that_holds() {
    use NotableReason::{MostAgreement, MostDisagreement, MostReplies, NextByScore};
    let chosen = |d: &RunData| -> Vec<(String, NotableReason)> {
        (run(d).notable_posts.into_iter())
            .map(|post| (post.post_id, post.reason))
            .collect()
    };
    let expect = |posts: &[(usize, usize, usize, usize)], expected: &[(&str, NotableReason)]| {
        let found = chosen(&responded(posts));
        let found: Vec<_> = found.iter().map(|(id, r)| (id.as_str(), *r)).collect();
        assert_eq!(found, expected, "{posts:?}");
    };
    expect(&[], &[]);
    // The order is that of the reasons, not of the scores.
    expect(
        &[
            (1, 0, 0, 3),
            (2, 0, 9, 0),
            (3, 2, 0, 0),
            (4, 1, 3, 0),
            (5, 1, 1, 0),
            (6, 1, 0, 0),
        ],
        &[
            ("p3", MostReplies),
            ("p2", MostAgreement),
            ("p1", MostDisagreement),
            ("p4", NextByScore),
            ("p5", NextByScore),
        ],
    );
    // One post leads in everything: the others did not get the most of anything.
    expect(
        &[(7, 3, 3, 3), (1, 0, 2, 0), (2, 0, 0, 1)],
        &[
            ("p7", MostReplies),
            ("p1", NextByScore),
            ("p2", NextByScore),
        ],
    );
    // Level with a post that is listed already, so this one has the most as well.
    expect(
        &[(7, 3, 2, 0), (1, 0, 2, 0)],
        &[("p7", MostReplies), ("p1", MostAgreement)],
    );
    // Among equals the higher score goes first, then the earlier post.
    expect(
        &[(1, 1, 0, 0), (5, 1, 1, 0)],
        &[("p5", MostReplies), ("p1", NextByScore)],
    );
    expect(
        &[(5, 1, 0, 0), (1, 1, 0, 0)],
        &[("p1", MostReplies), ("p5", NextByScore)],
    );

    // Responses to oneself do not count.
    let mut d = responded(&[]);
    d.posts.push(post("own", 0, 1, Some("p0"), None));
    assert!(chosen(&d).is_empty());

    // It says who wrote it and what they thought then.
    let mut d = responded(&[(3, 1, 2, 1)]);
    for s in d.states.iter_mut().filter(|s| s.agent_id == "a3") {
        s.stance = Some(if s.stage == Stage::Baseline {
            -0.5
        } else {
            1.0
        });
    }
    let r = run(&d);
    assert_eq!(
        r.notable_posts,
        [NotablePost {
            post_id: "p3".into(),
            reason: MostReplies,
            agent_id: "a3".into(),
            agent_name: "Agent 3".into(),
            occupation: "Baker".into(),
            round: 0,
            text: d.posts[3].content.clone(),
            stance: Some(-0.5),
            replies: 1,
            agrees: 2,
            disagrees: 1,
        }]
    );
    let export = crate::report::export::markdown(&crate::model::test_simulation(), &r);
    for part in [
        "| Agent 3, Baker | 100% | 1 | 2 | 1 | 1.00 |",
        "Most replies: 1 replies, 2 agree, 1 disagree.",
        "(Agent 3, Baker, first reaction)",
        "| Sentiment: neutral | 20 of 20 (100%) |",
        "| Point | Support | Neutral | Oppose | Consensus | News |",
    ] {
        assert!(export.contains(part), "{part} is missing from\n{export}");
    }
}

//! What the dashboard shows, counted again from the stored answers and posts.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::collections::HashMap;

use common::{Ask, Lab};
use serde_json::{Value, json};

fn list(value: &Value) -> &[Value] {
    value.as_array().unwrap()
}

fn close(found: &Value, expected: f64) {
    let found = found.as_f64().unwrap_or_else(|| panic!("no number"));
    assert!((found - expected).abs() < 1e-4, "{found} is not {expected}");
}

/// The last thing each person said up to a point, by person.
fn known<'a>(states: &[&'a Value], round: u64) -> Vec<&'a Value> {
    let mut last: HashMap<&str, &Value> = HashMap::new();
    for state in states {
        let id = state["agentId"].as_str().unwrap();
        let at = state["round"].as_u64().unwrap();
        if at <= round && last.get(id).is_none_or(|l| l["round"].as_u64() < Some(at)) {
            last.insert(id, state);
        }
    }
    last.into_values().collect()
}

fn numbers(states: &[&Value], field: &str) -> Vec<f64> {
    states.iter().filter_map(|s| s[field].as_f64()).collect()
}

/// 1 minus the standard deviation.
fn agreement(states: &[&Value]) -> f64 {
    let stances = numbers(states, "stance");
    let many = stances.len() as f64;
    let mean = stances.iter().sum::<f64>() / many;
    let spread = stances.iter().map(|s| (s - mean).powi(2)).sum::<f64>() / many;
    1.0 - spread.sqrt()
}

fn check_moods(shares: &Value, states: &[&Value]) {
    let felt = numbers(states, "sentiment");
    let count = |of: fn(f64) -> bool| felt.iter().filter(|v| of(**v)).count();
    for (name, expected) in [
        ("positive", count(|v| v >= 0.2)),
        ("neutral", count(|v| v > -0.2 && v < 0.2)),
        ("negative", count(|v| v <= -0.2)),
    ] {
        assert_eq!(shares[name]["count"], expected, "{name}");
        assert_eq!(shares[name]["total"], felt.len());
        close(&shares[name]["share"], expected as f64 / felt.len() as f64);
    }
}

/// `[replies, agrees, disagrees]` from others, for each post that got any.
fn responses(file: &Value) -> HashMap<&str, [u32; 3]> {
    let authors: HashMap<&str, &Value> = list(&file["posts"])
        .iter()
        .map(|p| (p["id"].as_str().unwrap(), &p["agentId"]))
        .collect();
    let mut got: HashMap<&str, [u32; 3]> = HashMap::new();
    for post in list(&file["posts"]) {
        if let Some(parent) = post["parentId"].as_str()
            && *authors[parent] != post["agentId"]
        {
            got.entry(parent).or_default()[0] += 1;
        }
    }
    for reaction in list(&file["reactions"]) {
        let post = reaction["postId"].as_str().unwrap();
        if *authors[post] != reaction["agentId"] {
            let at = if reaction["kind"] == "agree" { 1 } else { 2 };
            got.entry(post).or_default()[at] += 1;
        }
    }
    got
}

fn weight([replies, agrees, disagrees]: [u32; 3]) -> f64 {
    f64::from(replies) * 2.0 + f64::from(agrees) + f64::from(disagrees) / 2.0
}

fn check_voices(file: &Value) {
    let got = responses(file);
    let mut scores: HashMap<&str, f64> = HashMap::new();
    for post in list(&file["posts"]) {
        if let Some(got) = got.get(post["id"].as_str().unwrap()) {
            *scores.entry(post["agentId"].as_str().unwrap()).or_default() += weight(*got);
        }
    }
    let all: f64 = scores.values().sum();
    let top = list(&file["results"]["voices"]["top"]);
    assert_eq!(top.len(), scores.len().min(8));
    let mut ranked: Vec<f64> = scores.values().copied().collect();
    ranked.sort_by(|a, b| b.total_cmp(a));
    for (voice, score) in top.iter().zip(ranked) {
        close(&voice["score"], score);
        close(&voice["score"], scores[voice["agentId"].as_str().unwrap()]);
        close(&voice["share"], score / all);
    }
}

fn check_notable(file: &Value) {
    let got = responses(file);
    let notable = list(&file["results"]["notablePosts"]);
    assert_eq!(notable.len(), got.len().min(5));
    let mut listed = Vec::new();
    for post in notable {
        let id = post["postId"].as_str().unwrap();
        assert!(!listed.contains(&id));
        listed.push(id);
        let stored = list(&file["posts"]).iter().find(|p| p["id"] == id).unwrap();
        assert_eq!(post["text"], stored["content"]);
        assert_eq!(post["round"], stored["round"]);
        let author = list(&file["agents"])
            .iter()
            .find(|a| a["id"] == stored["agentId"])
            .unwrap();
        assert_eq!(post["agentId"], author["id"]);
        assert_eq!(post["agentName"], author["name"]);
        assert_eq!(post["occupation"], author["occupation"]);
        let counts = ["replies", "agrees", "disagrees"].map(|kind| post[kind].as_u64().unwrap());
        assert_eq!(counts, got[id].map(u64::from));
        let most = |at: usize| got.values().map(|counts| u64::from(counts[at])).max();
        match post["reason"].as_str().unwrap() {
            "mostReplies" => assert_eq!(Some(counts[0]), most(0)),
            "mostAgreement" => assert_eq!(Some(counts[1]), most(1)),
            "mostDisagreement" => assert_eq!(Some(counts[2]), most(2)),
            reason => assert_eq!(reason, "nextByScore"),
        }
    }
    // Nothing that is left out scores higher than what was filled up with.
    let left = got.iter().filter(|(id, _)| !listed.contains(id));
    let left = left.map(|(_, counts)| weight(*counts)).fold(0.0, f64::max);
    for post in notable.iter().filter(|p| p["reason"] == "nextByScore") {
        assert!(weight(got[post["postId"].as_str().unwrap()]) >= left);
    }
}

/// The flag of every question against its warning and against the answers.
fn check_doubt(results: &Value) {
    let warned = |id: &Value| {
        list(&results["reliability"]["warnings"])
            .iter()
            .any(|w| w["kind"] == "missingAnswers" && w["outcomeId"] == *id)
    };
    let expected = |responses: &Value, mut counts: Vec<u64>| {
        counts.sort_unstable();
        let missing =
            responses["unclear"].as_u64().unwrap() + responses["noReply"].as_u64().unwrap();
        let gap = counts.pop().zip(counts.pop()).map(|(a, b)| a - b);
        missing > 0
            && (missing * 10 >= responses["asked"].as_u64().unwrap()
                || gap.is_some_and(|gap| missing >= gap))
    };
    let support = &results["support"];
    let sides = |bands: &Value| {
        ["support", "oppose"]
            .map(|band| bands[band]["count"].as_u64().unwrap())
            .to_vec()
    };
    let flag = &support["responses"]["inDoubt"];
    assert_eq!(
        *flag,
        expected(&support["responses"], sides(&support["latest"]))
    );
    assert_eq!(*flag, warned(&Value::Null));
    assert_eq!(
        support["baselineResponses"]["inDoubt"],
        expected(&support["baselineResponses"], sides(&support["baseline"]))
    );
    for decision in list(&results["decisions"]) {
        let responses = &decision["responses"];
        let counts = |when: &str| match decision["kind"].as_str() {
            Some("choice") => list(&decision["options"])
                .iter()
                .map(|option| option[when]["count"].as_u64().unwrap())
                .collect(),
            _ => Vec::new(),
        };
        assert_eq!(
            responses["inDoubt"],
            expected(responses, counts("latest")),
            "{decision}"
        );
        assert_eq!(responses["inDoubt"], warned(&decision["outcomeId"]));
        let first = &decision["baselineResponses"];
        if !first.is_null() {
            assert_eq!(first["inDoubt"], expected(first, counts("baseline")));
        }
    }
}

async fn export(lab: &Lab, id: &str) -> Value {
    let file = lab
        .call("simulations/export", json!({"id": id, "format": "json"}))
        .await;
    serde_json::from_str(file["content"].as_str().unwrap()).unwrap()
}

/// Something that differs from person to person and stays the same for each.
fn who(ask: &Ask<'_>) -> usize {
    ask.system.bytes().map(usize::from).sum()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_with_gaps_adds_up() {
    let lab = Lab::scripted(|ask, mut reply| {
        let me = who(ask);
        if ask.user.contains("in private") || ask.user.contains("Do the one thing") {
            reply["sentiment"] = json!(["very negative", "mixed", "positive", "no idea"][me % 4]);
        }
        if ask.user.contains("in private") && me.is_multiple_of(5) {
            reply["stance"] = json!("It depends on who asks");
            reply["q1"] = json!("Whatever my sister does");
        }
        reply
    })
    .await;
    let mut config = lab.config();
    config["population"] = json!({"size": 24});
    let (id, state, results) = lab.run(config).await;
    assert_eq!(state["status"], "completed", "{state}");
    let file = export(&lab, &id).await;
    assert_eq!(file["results"], results);

    let first: Vec<&Value> = list(&file["states"]["baseline"]).iter().collect();
    let last: Vec<&Value> = list(&file["states"]["final"]).iter().collect();
    let mut talk = first.clone();
    talk.extend(list(&file["states"]["rounds"]));
    let opinion = list(&results["opinion"]);
    assert_eq!(opinion.len(), 5);
    for point in opinion {
        let views = match point["stage"].as_str().unwrap() {
            "final" => last.clone(),
            _ => known(&talk, point["round"].as_u64().unwrap()),
        };
        close(&point["consensus"]["score"], agreement(&views));
    }
    assert_eq!(opinion[4]["consensus"], results["consensus"]);

    let mood = &results["sentiment"];
    assert!(mood["positive"]["total"].as_u64() < Some(24), "{mood}");
    check_moods(mood, &last);
    check_moods(&mood["baseline"], &first);
    check_voices(&file);
    check_notable(&file);
    assert!(!list(&results["notablePosts"]).is_empty());
    check_doubt(&results);
    let headline = &state["headline"];
    assert_eq!(
        headline["supportResponses"],
        results["support"]["responses"]
    );
    assert_eq!(
        headline["topDecisionResponses"],
        results["decisions"][0]["responses"]
    );
}

/// No discussion, and no one says how they feel.
#[tokio::test(flavor = "multi_thread")]
async fn a_run_without_moods_and_talk_has_nothing_to_show() {
    let lab = Lab::scripted(|ask, mut reply| {
        if ask.user.contains("in private") {
            reply["sentiment"] = json!("no idea");
        }
        reply
    })
    .await;
    let mut config = lab.config();
    config["rounds"] = json!(0);
    config["events"] = json!([]);
    let (id, state, results) = lab.run(config).await;
    assert_eq!(state["status"], "completed", "{state}");
    for name in ["positive", "neutral", "negative", "baseline"] {
        assert_eq!(results["sentiment"][name], Value::Null, "{name}");
    }
    assert_eq!(results["voices"]["top"], json!([]));
    assert_eq!(results["notablePosts"], json!([]));
    assert_eq!(list(&results["opinion"]).len(), 1);
    assert_eq!(results["opinion"][0]["consensus"], results["consensus"]);
    check_doubt(&results);

    // The same setup twice, both complete and with every position clear.
    let copy = lab.call("simulations/duplicate", json!({"id": id})).await;
    let copy = copy["id"].as_str().unwrap();
    lab.finish(copy).await;
    let compared = lab
        .call("simulations/compare", json!({"a": id, "b": copy}))
        .await;
    assert_eq!(compared["caveat"], Value::Null, "{compared}");
    assert_eq!(compared["supportResponses"]["a"]["inDoubt"], false);
    assert_eq!(compared["decisions"][0]["caveat"], Value::Null);
}

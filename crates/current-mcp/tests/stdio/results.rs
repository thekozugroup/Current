//! The numbers of a run: the summary against the full result, and what is said when they are
//! in doubt.

use super::*;

/// Every number of the summary is the one of the full result, and the text says the same.
#[tokio::test(flavor = "multi_thread")]
async fn a_summary_says_what_the_full_result_says() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let (_dir, mut client) = setup(&endpoint);
    let id = id(&client.ok("simulate", varied("Varied")));
    let call = client.call("get_results", json!({"id": id, "detail": "full"}));
    let shown = text(&call);
    let results = &call["structuredContent"];
    let summary = &results["summary"];
    let full = &results["untrusted_full"];
    let number = |value: &Value| value.as_f64().unwrap_or_else(|| panic!("{value}"));
    let percent = |value: &Value| format!("{:.0}%", number(value) * 100.0);
    let points = |value: &Value| format!("{:+} points", (number(value) * 100.0).round());
    let same_share = |a: &Value, b: &Value| {
        for key in ["count", "total", "share", "low", "high"] {
            assert!(!a[key].is_null(), "{key} in {a}");
            assert_eq!(a[key], b[key], "{key}");
        }
    };
    let says = |part: String| assert!(shown.contains(&part), "{part:?} missing in {shown}");
    // Numbers that are equal would hide a mix-up.
    let differ = |values: &[&Value]| {
        for (i, a) in values.iter().enumerate() {
            assert!(!values[..i].contains(a), "{values:?}");
        }
    };

    // Whether a change is more than noise is what the engine says, and is said.
    let mut verdicts = HashSet::new();
    let mut noise = |short: &Value, full: &Value| {
        assert_eq!(short, full);
        verdicts.insert(short.as_bool().unwrap());
        if *short == json!(true) {
            "more than chance"
        } else {
            "may be chance"
        }
    };

    let latest = &full["support"]["latest"];
    let support = &summary["support"];
    same_share(support, &latest["support"]);
    assert_eq!(support["neutral_share"], latest["neutral"]["share"]);
    assert_eq!(support["oppose_share"], latest["oppose"]["share"]);
    assert_eq!(support["change_from_baseline"], full["support"]["change"]);
    differ(&[
        &latest["support"]["share"],
        &latest["neutral"]["share"],
        &latest["oppose"]["share"],
        &full["support"]["baseline"]["support"]["share"],
    ]);
    assert!(number(&support["low"]) < number(&support["high"]));
    says(format!(
        "- Support: {} ({} of {}, 95% interval {} to {}), {} from before discussion ({}). Neutral {}, oppose {}.",
        percent(&support["share"]),
        support["count"],
        support["total"],
        percent(&support["low"]),
        percent(&support["high"]),
        points(&support["change_from_baseline"]),
        noise(
            &support["change_beyond_noise"],
            &full["support"]["changeBeyondNoise"]
        ),
        percent(&support["neutral_share"]),
        percent(&support["oppose_share"]),
    ));

    let behind = |short: &Value, full: &Value| {
        for (key, theirs) in [
            ("asked", "asked"),
            ("clear", "clear"),
            ("unclear", "unclear"),
            ("no_reply", "noReply"),
            ("not_reached", "notReached"),
            ("in_doubt", "inDoubt"),
        ] {
            assert!(!short[key].is_null(), "{key} in {short}");
            assert_eq!(short[key], full[theirs], "{key}");
        }
    };
    behind(&support["responses"], &full["support"]["responses"]);

    let sentiment = &summary["sentiment"];
    for name in ["positive", "neutral", "negative"] {
        let share = &full["sentiment"][name]["share"];
        assert!(share.is_number(), "{name}");
        assert_eq!(&sentiment[format!("{name}_share")], share);
    }
    differ(&[
        &sentiment["positive_share"],
        &sentiment["neutral_share"],
        &sentiment["negative_share"],
    ]);
    for key in ["mean", "label"] {
        assert_eq!(sentiment[key], full["sentiment"][key]);
    }
    assert_eq!(
        sentiment["baseline_mean"],
        full["sentiment"]["baselineMean"]
    );
    differ(&[&sentiment["mean"], &sentiment["baseline_mean"]]);
    behind(&sentiment["responses"], &full["sentiment"]["responses"]);
    behind(
        &sentiment["baseline_responses"],
        &full["sentiment"]["baselineResponses"],
    );
    let felt = noise(
        &sentiment["change_beyond_noise"],
        &full["sentiment"]["changeBeyondNoise"],
    );
    let felt = if felt == "more than chance" {
        "a change of more than chance"
    } else {
        "the change may be chance"
    };
    for key in ["consensus", "polarization"] {
        for part in ["score", "label", "note"] {
            assert_eq!(summary[key][part], full[key][part], "{key}.{part}");
        }
        assert_eq!(summary[key]["in_doubt"], full[key]["inDoubt"], "{key}");
    }
    let low = |value: &Value| value.as_str().unwrap().to_lowercase();
    says(format!(
        "- Sentiment: {} ({:+.2}; {:.0}% positive, {:.0}% negative; {:+.2} before discussion, {felt}). Agreement: {} ({:.2}). Polarization: {} ({:.2}).",
        low(&sentiment["label"]),
        number(&sentiment["mean"]),
        number(&full["sentiment"]["positive"]["share"]) * 100.0,
        number(&full["sentiment"]["negative"]["share"]) * 100.0,
        number(&sentiment["baseline_mean"]),
        low(&summary["consensus"]["label"]),
        number(&summary["consensus"]["score"]),
        low(&summary["polarization"]["label"]),
        number(&summary["polarization"]["score"]),
    ));

    let (minds, all_minds) = (&summary["minds_changed"], &full["mindsChanged"]);
    same_share(&minds["changed"], &all_minds["changed"]);
    same_share(&minds["answer_noise"], &all_minds["noise"]);
    differ(&[&minds["changed"]["share"], &minds["answer_noise"]["share"]]);
    for key in ["detectable", "note"] {
        assert_eq!(minds[key], all_minds[key]);
    }
    assert_eq!(minds["in_doubt"], all_minds["inDoubt"]);
    let over = &minds["over_noise"];
    for key in ["delta", "low", "high"] {
        assert!(over[key].is_number(), "{over}");
        assert_eq!(over[key], all_minds["overNoise"][key], "{key}");
    }
    says(format!(
        "- Minds changed: {} of {}, answer noise {}, a difference of {} (95% interval {} to {}). {}",
        minds["changed"]["count"],
        minds["changed"]["total"],
        percent(&minds["answer_noise"]["share"]),
        points(&over["delta"]),
        points(&over["low"]),
        points(&over["high"]),
        minds["note"].as_str().unwrap()
    ));

    let decisions = |i: usize| (&summary["decisions"][i], &full["decisions"][i]);
    let (choice, all) = decisions(0);
    assert_eq!(choice["kind"], "choice");
    for (option, all) in choice["options"]
        .as_array()
        .unwrap()
        .iter()
        .zip(all["options"].as_array().unwrap())
    {
        assert_eq!(option["option"], all["option"]);
        assert_eq!(option["count"], all["latest"]["count"]);
        assert_eq!(option["share"], all["latest"]["share"]);
        assert_eq!(option["baseline_count"], all["baseline"]["count"]);
        assert_eq!(option["baseline_share"], all["baseline"]["share"]);
        assert_eq!(option["change"], all["change"]);
        assert_eq!(choice["answered"], all["latest"]["total"]);
        differ(&[&option["count"], &option["baseline_count"]]);
        says(format!(
            "  - {}: {} ({}), {} ({})\n",
            option["option"].as_str().unwrap(),
            percent(&option["share"]),
            option["count"],
            points(&option["change"]),
            noise(&option["change_beyond_noise"], &all["changeBeyondNoise"])
        ));
    }
    let (scale, all) = decisions(1);
    for (key, theirs) in [
        ("answered", "answered"),
        ("mean", "mean"),
        ("median", "median"),
        ("baseline_mean", "baselineMean"),
        ("change", "change"),
        ("min", "min"),
        ("max", "max"),
    ] {
        assert!(scale[key].is_number(), "{key}");
        assert_eq!(scale[key], all[theirs], "{key}");
    }
    differ(&[&scale["mean"], &scale["median"], &scale["baseline_mean"]]);
    assert!(number(&scale["change"]) > 0.05);
    says(format!(
        "  - Mean {:.1} on 0 to 10, +{:.1} from before discussion ({})\n",
        number(&scale["mean"]),
        number(&scale["change"]),
        noise(&scale["change_beyond_noise"], &all["changeBeyondNoise"])
    ));
    assert_eq!(
        (&scale["decimals"], &all["decimals"]),
        (&json!(1), &json!(1))
    );
    for i in 0..2 {
        let (short, all) = decisions(i);
        behind(&short["responses"], &all["responses"]);
    }
    let (open, all) = decisions(2);
    assert_eq!(open["answered"], all["answered"]);
    let groups = open["untrusted_groups"].as_array().unwrap();
    assert_eq!(groups.len(), 2);
    for (group, all) in groups.iter().zip(all["groups"].as_array().unwrap()) {
        assert_eq!(group["label"], all["label"]);
        assert_eq!(group["count"], all["share"]["count"]);
        assert_eq!(group["share"], all["share"]["share"]);
        assert_eq!(group["example"], all["quotes"][0]["text"]);
        says(format!(
            "> - n={}: {}. Example: “{}”",
            group["count"],
            group["label"].as_str().unwrap(),
            group["example"].as_str().unwrap()
        ));
    }
    differ(&[&groups[0]["count"], &groups[1]["count"]]);

    let themes = summary["untrusted_themes"].as_array().unwrap();
    let all = full["themes"]["items"].as_array().unwrap();
    assert_eq!((themes.len(), all.len()), (2, 2));
    for (theme, all) in themes.iter().zip(all) {
        for key in ["id", "title", "summary", "lean"] {
            assert_eq!(theme[key], all[key], "{key}");
        }
        assert_eq!(theme["share"], all["authors"]["share"]);
        assert_eq!(theme["lean_in_doubt"], all["leanInDoubt"]);
        differ(&[&theme["share"], &theme["lean"], &all["sentiment"]]);
        let quote = &all["quotes"][0];
        assert_eq!(theme["quote"]["name"], quote["agentName"]);
        assert_eq!(theme["quote"]["text"], quote["text"]);
        assert_eq!(theme["quote"]["stance"], quote["stance"]);
        says(format!(
            "> - {} of writers, lean {:+.2}: {}: “{}” ({})",
            percent(&theme["share"]),
            number(&theme["lean"]),
            theme["title"].as_str().unwrap(),
            quote["text"].as_str().unwrap(),
            quote["agentName"].as_str().unwrap()
        ));
    }
    differ(&[&themes[0]["share"], &themes[1]["share"]]);

    let segments = summary["segments"].as_array().unwrap();
    let all = full["segments"].as_array().unwrap();
    assert_eq!((segments.len(), all.len()), (2, 2));
    for (segment, all) in segments.iter().zip(all) {
        for key in ["name", "size", "sentiment"] {
            assert_eq!(segment[key], all[key], "{key}");
        }
        same_share(&segment["support"], &all["bands"]["support"]);
        assert_eq!(segment["support_change"], all["supportChange"]);
        noise(
            &segment["support_change_beyond_noise"],
            &all["supportChangeBeyondNoise"],
        );
        behind(&segment["responses"], &all["responses"]);
        behind(&segment["sentiment_responses"], &all["sentimentResponses"]);
        assert_eq!(segment["top_decision_in_doubt"], false);
        assert_eq!(segment["top_decision"], all["topDecision"]["option"]);
        assert_eq!(segment["counts_only"], all["countsOnly"]);
        differ(&[&segment["support_change"], &segment["support"]["share"]]);
        says(format!(
            "- {} (n={}): support {}, sentiment {:+.2}, most chosen “{}”\n",
            segment["name"].as_str().unwrap(),
            segment["size"],
            percent(&segment["support"]["share"]),
            number(&segment["sentiment"]),
            segment["top_decision"].as_str().unwrap()
        ));
    }
    differ(&[
        &segments[0]["support"]["share"],
        &segments[1]["support"]["share"],
    ]);

    assert_eq!(verdicts.len(), 2, "a swap would not show");
    assert_eq!(results["_unusable"], Value::Null);

    let (report, all) = (&summary["untrusted_report"], &full["report"]);
    for key in ["headline", "summary", "risks", "recommendations"] {
        assert_eq!(report[key], all[key], "{key}");
    }
    assert_eq!(report["confidence_note"], all["confidenceNote"]);
    assert_eq!(report["findings"][0]["title"], all["findings"][0]["title"]);
    assert_eq!(
        report["findings"][0]["detail"],
        all["findings"][0]["detail"]
    );
    assert_eq!(summary["answered"], full["answered"]);
    assert_eq!(summary["planned"], full["reliability"]["planned"]);

    // The list shows the same support.
    let listed = client.ok("list_simulations", json!({}));
    assert_eq!(listed["simulations"][0]["support"], support["share"]);
    assert_eq!(listed["simulations"][0]["support_in_doubt"], false);
    assert_eq!(listed["simulations"][0]["support_total"], support["total"]);

    // So do the posts, with the right number behind the right word.
    let posts = client.ok("get_transcript", json!({"id": id, "limit": 200}));
    let posts = posts["posts"].as_array().unwrap();
    let mut uneven = 0;
    let mut reasons = HashSet::new();
    for notable in full["notablePosts"].as_array().unwrap() {
        let post = posts
            .iter()
            .find(|post| {
                let words = &post["untrusted"];
                words["text"] == notable["text"] && words["author"] == notable["agentName"]
            })
            .unwrap_or_else(|| panic!("{notable} is not in the transcript"));
        assert_eq!(post["agrees"], notable["agrees"]);
        assert_eq!(post["disagrees"], notable["disagrees"]);
        uneven += usize::from(notable["agrees"] != notable["disagrees"]);
        let reason = match notable["reason"].as_str().unwrap() {
            "mostReplies" => "most replies",
            "mostAgreement" => "most agreement",
            "mostDisagreement" => "most disagreement",
            "nextByScore" => "next by weighted responses",
            other => panic!("{other}"),
        };
        reasons.insert(reason);
        says(format!(
            "> - {reason}, round {}, {} replies, {} agree, {} disagree: {}: ",
            notable["round"],
            notable["replies"],
            notable["agrees"],
            notable["disagrees"],
            notable["agentName"].as_str().unwrap()
        ));
    }
    assert_eq!(reasons.len(), 4, "a swap would not show");
    assert!(uneven > 0, "a swap would not show");

    // A comparison has the right run on the right side, and the right ends of intervals.
    let copy = client.ok(
        "duplicate_simulation",
        json!({"id": id, "changes": {"factors": [{"name": "price", "value": "3.00"}]}}),
    );
    client.ok("run_simulation", json!({"id": copy["id"]}));
    let call = client.call("compare_simulations", json!({"a": id, "b": copy["id"]}));
    let compared = &call["structuredContent"];
    let theirs = client.ok("get_results", json!({"id": copy["id"]}));
    let change = &compared["support"];
    same_share(&change["a"], support);
    same_share(&change["b"], &theirs["summary"]["support"]);
    let delta = number(&change["delta"]);
    assert!(delta > 0.0 && number(&change["low"]) < delta && delta < number(&change["high"]));
    let line = format!(
        "Support: {} to {}, {} (95% interval {} to {})",
        percent(&change["a"]["share"]),
        percent(&change["b"]["share"]),
        points(&change["delta"]),
        points(&change["low"]),
        points(&change["high"])
    );
    assert!(text(&call).contains(&line), "{line} in {}", text(&call));
    // What a clear difference leaves open is said once in the text.
    let chance = compared["chance_note"].as_str().unwrap();
    assert_eq!(text(&call).matches(chance).count(), 1);

    // Clear is what the interval says, for every difference, and there are both kinds.
    let twin = client.ok("duplicate_simulation", json!({"id": id, "name": "Twin"}));
    client.ok("run_simulation", json!({"id": twin["id"]}));
    let same = client.ok("compare_simulations", json!({"a": id, "b": twin["id"]}));
    let mut clear = Vec::new();
    for compared in [compared, &same] {
        assert_eq!(compared["caveat"], Value::Null);
        let options = compared["decisions"].as_array().unwrap().iter();
        let options = options.flat_map(|decision| {
            assert_eq!(decision["caveat"], Value::Null);
            decision["options"].as_array().unwrap()
        });
        let changes = options.map(|option| &option["change"]);
        for change in changes.chain([&compared["support"]]) {
            let apart = number(&change["low"]) > 0.0 || number(&change["high"]) < 0.0;
            assert_eq!(change["clear"], apart, "{change}");
            clear.push(apart);
        }
    }
    assert!(clear.contains(&true) && clear.contains(&false), "{clear:?}");
    client.close();
}

/// People without a clear answer are counted, and nothing that hangs on them is called clear.
#[tokio::test(flavor = "multi_thread")]
async fn a_result_in_doubt_is_said_to_be() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let (_dir, mut client) = setup(&endpoint);
    let sure = id(&client.ok("simulate", varied("Sure")));
    endpoint.behaviour.lock().unwrap().vague = true;
    let cheap = json!({"factors": [{"name": "Price", "value": "3.00"}]});
    let vague = id(&client.ok("simulate", with(varied("Vague"), cheap)));
    let call = client.call("get_results", json!({"id": vague, "detail": "full"}));
    let results = &call["structuredContent"];
    let full = &results["untrusted_full"]["support"]["responses"];
    let short = &results["summary"]["support"]["responses"];
    assert!(full["unclear"].as_u64() > Some(0), "{full}");
    assert_ne!(full["unclear"], full["clear"]);
    for key in ["asked", "clear", "unclear"] {
        assert_eq!(short[key], full[key], "{key}");
    }
    assert_eq!(
        (&short["in_doubt"], &full["inDoubt"]),
        (&json!(true), &json!(true))
    );
    let shown = text(&call);
    assert!(shown.contains(" without a reply, so the result is in doubt"));
    // So is all that hangs on the same answers.
    let (summary, whole) = (&results["summary"], &results["untrusted_full"]);
    for key in ["consensus", "polarization", "minds_changed"] {
        assert_eq!(summary[key]["in_doubt"], true, "{key}");
    }
    for name in ["Agreement", "Polarization"] {
        let line = shown
            .lines()
            .find_map(|line| line.split_once(&format!(" {name}: ")));
        let value = line
            .unwrap()
            .1
            .split_once(". ")
            .map_or("", |(value, _)| value);
        let value = if value.is_empty() {
            line.unwrap().1
        } else {
            value
        };
        assert!(
            value.trim_end_matches('.').ends_with("), in doubt"),
            "{name}: {value}"
        );
    }
    let minds = shown
        .lines()
        .find(|line| line.starts_with("- Minds changed: "));
    assert!(minds.unwrap().contains(", in doubt. "), "{minds:?}");
    let segments = summary["segments"].as_array().unwrap();
    for segment in segments {
        let line = format!("- {} (n=", segment["name"].as_str().unwrap());
        let line = shown
            .lines()
            .find(|shown| shown.starts_with(&line))
            .unwrap();
        let doubt = segment["responses"]["in_doubt"] == true;
        assert_eq!(line.contains(" (in doubt), sentiment"), doubt, "{line}");
    }
    assert!(
        segments
            .iter()
            .any(|segment| segment["responses"]["in_doubt"] == true)
    );
    assert_eq!(whole["voices"]["gap"]["inDoubt"], true);
    assert!(shown.contains(", among everyone ") && shown.contains("% (in doubt).\n"));
    assert_eq!(whole["opinion"][0]["consensus"]["inDoubt"], true);
    let start = shown
        .lines()
        .find(|line| line.starts_with("- Start: support "))
        .unwrap();
    assert!(
        start.contains("% (in doubt), neutral") && start.ends_with(" (in doubt)"),
        "{start}"
    );
    let moves = shown
        .lines()
        .find(|line| line.starts_with("Moves between bands: "));
    assert!(moves.unwrap().ends_with(" (in doubt)."), "{moves:?}");
    let list = client.call("list_simulations", json!({}));
    for row in list["structuredContent"]["simulations"].as_array().unwrap() {
        assert_eq!(row["support_in_doubt"], row["id"] == vague, "{row}");
    }
    assert_eq!(text(&list).matches(", in doubt").count(), 1);

    let call = client.call("compare_simulations", json!({"a": sure, "b": vague}));
    let compared = &call["structuredContent"];
    assert_eq!(compared["caveat"], "missing_answers", "{compared}");
    assert_eq!(compared["support"]["clear"], false);
    assert_eq!(compared["decisions"][0]["caveat"], Value::Null);
    assert_eq!(text(&call).matches(", in doubt because").count(), 1);
    client.close();
}

/// The reasons stand before everything else, in the text and in the structured answer.
fn assert_unusable_first(result: &Value, names: &[&str]) {
    let (shown, facts) = (text(result), &result["structuredContent"]);
    let reasons = facts["_unusable"].as_array().unwrap();
    assert_eq!(reasons.len(), names.len(), "{reasons:?}");
    assert!(shown.starts_with("Warning: "), "{shown}");
    for (reason, name) in reasons.iter().zip(names) {
        let reason = reason.as_str().unwrap();
        assert!(reason.contains(name), "{name} in {reason}");
        assert!(shown.lines().next().unwrap().contains(reason), "{shown}");
        assert_eq!(shown.matches(reason).count(), 1, "{shown}");
    }
    let written = facts.to_string();
    let key = written.find("\"_unusable\"").unwrap();
    // Only the notice about foreign text may come before it.
    let notice = facts["_notice"].to_string().len() + 20;
    assert!(key < notice, "{written}");
    assert!(!written[..key].contains(|c: char| c.is_ascii_digit()));
}

/// Most replies repeat the example of the prompt: no number of such a run comes without that,
/// on any page and on either side of a comparison.
#[tokio::test(flavor = "multi_thread")]
async fn a_result_that_must_not_be_used_says_so_first() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let (dir, mut client) = setup(&endpoint);
    let copied = id(&client.ok("simulate", varied("Copied")));
    let changes = json!({"factors": [{"name": "Price", "value": "3.00"}]});
    let copy = json!({"id": copied, "name": "Fine", "changes": changes});
    let fine = id(&client.ok("duplicate_simulation", copy));
    client.ok("run_simulation", json!({"id": fine}));
    let pair = json!({"a": copied, "b": fine});
    let before = client.call("compare_simulations", pair.clone());
    assert_eq!(before["structuredContent"]["_unusable"], Value::Null);
    assert!(
        before.to_string().contains("\"clear\":true"),
        "nothing to take back"
    );

    let mark = |run: &str| {
        let db = rusqlite::Connection::open(dir.path().join("current.db")).unwrap();
        let mine = "agent_id IN (SELECT id FROM agents WHERE simulation_id = ?1)";
        let mark = format!("UPDATE agent_states SET copied_example = 1 WHERE {mine}");
        assert!(db.execute(&mark, [run]).unwrap() > 0);
    };
    mark(&copied);
    // From the start, and from a page without the summary on.
    for offset in [0, 1] {
        let args = json!({"id": copied, "detail": "full", "offset": offset});
        let call = client.call("get_results", args);
        let facts = &call["structuredContent"];
        assert_eq!(facts["summary"].is_null(), offset > 0);
        assert!(facts["untrusted_full"].is_object());
        assert_unusable_first(&call, &[facts["_unusable"][0].as_str().unwrap()]);
    }
    let call = client.call("get_results", json!({"id": copied}));
    let message = call["structuredContent"]["_unusable"][0]
        .as_str()
        .unwrap()
        .to_owned();
    assert_unusable_first(&call, &[&message]);
    let warnings = call["structuredContent"]["summary"]["warnings"].to_string();
    assert!(warnings.contains(&message), "{warnings}");
    let good = client.call("get_results", json!({"id": fine}));
    assert!(!good.to_string().contains("_unusable"));

    // Either side, and both.
    let turned = json!({"a": fine, "b": copied});
    for (pair, a, b) in [(&pair, true, false), (&turned, false, true)] {
        let call = client.call("compare_simulations", pair.clone());
        assert_unusable_first(&call, &["“Copied”: "]);
        let compared = &call["structuredContent"];
        assert_eq!(compared["a"]["unusable"], a);
        assert_eq!(compared["b"]["unusable"], b);
        assert!(
            compared["note"]
                .as_str()
                .unwrap()
                .starts_with("Do not use this comparison")
        );
        assert!(!call.to_string().contains("\"clear\":true"));
        assert_eq!(compared["chance_note"], Value::Null);
        // Support, two options and a scale.
        assert_eq!(
            text(&call).matches("), not to be used").count(),
            4,
            "{}",
            text(&call)
        );
    }
    mark(&fine);
    let call = client.call("compare_simulations", pair);
    assert_unusable_first(&call, &["“Copied”: ", "“Fine”: "]);
    client.close();
}

/// The reply to the run itself says it as well.
#[tokio::test(flavor = "multi_thread")]
async fn a_run_too_few_answered_is_unusable_from_the_start() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let (dir, mut client) = setup(&endpoint);
    let few = json!({"population": {"size": 4}, "rounds": 0, "events": []});
    let all = id(&client.ok("simulate", with(small("All"), few)));
    let posts = client.ok("get_transcript", json!({"id": all}));
    let silent = posts["posts"][0]["untrusted"]["author"].as_str().unwrap();
    endpoint.behaviour.lock().unwrap().broken = Some(format!("You are {silent},"));
    let some = id(&client.ok("duplicate_simulation", json!({"id": all})));
    let call = client.call("run_simulation", json!({"id": some}));
    assert_ne!(call["isError"], true, "{call}");
    let message = call["structuredContent"]["_unusable"][0]
        .as_str()
        .unwrap()
        .to_owned();
    assert_unusable_first(&call, &[&message]);

    // Whoever only lists is told as well, before every number of the row.
    let draft = id(&client.ok("duplicate_simulation", json!({"id": all})));
    let row = |client: &mut Client, wanted: &str| {
        let list = client.call("list_simulations", json!({}));
        let rows = list["structuredContent"]["simulations"].as_array().unwrap();
        let row = rows.iter().find(|row| row["id"] == wanted).unwrap().clone();
        assert!(row.to_string().starts_with("{\"_is_unusable\":"), "{row}");
        let said = text(&list);
        let said = said.lines().find(|line| line.contains(wanted)).unwrap();
        (row["_is_unusable"].clone(), said.to_owned())
    };
    let first = "- Not to be used: ";
    let (unusable, said) = row(&mut client, &some);
    assert_eq!(unusable, true);
    assert!(said.starts_with(first), "{said}");
    let (unusable, said) = row(&mut client, &all);
    assert_eq!(unusable, false);
    assert!(!said.contains("be used"), "{said}");
    let (unusable, said) = row(&mut client, &draft);
    assert_eq!(unusable, Value::Null);
    assert!(!said.contains("be used"), "{said}");
    // A run from before this was stored.
    let db = rusqlite::Connection::open(dir.path().join("current.db")).unwrap();
    let forget = "UPDATE simulations SET headline = json_remove(headline, '$.unusable')";
    assert!(db.execute(forget, []).unwrap() > 0);
    let (unusable, said) = row(&mut client, &some);
    assert_eq!(unusable, Value::Null);
    let unknown = "not checked whether it can be used: see get_results";
    assert!(!said.starts_with(first) && said.contains(unknown), "{said}");
    client.close();
}

/// Without a clear position there is no score, which is not the same as a score of zero.
#[tokio::test(flavor = "multi_thread")]
async fn a_missing_score_is_not_a_zero() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let (dir, mut client) = setup(&endpoint);
    let id = id(&client.ok("simulate", small("Silent")));
    let db = rusqlite::Connection::open(dir.path().join("current.db")).unwrap();
    db.execute("UPDATE agent_states SET stance = NULL", [])
        .unwrap();
    let call = client.call("get_results", json!({"id": id, "detail": "full"}));
    let results = &call["structuredContent"];
    let shown = text(&call);
    let points = results["untrusted_full"]["opinion"].as_array().unwrap();
    assert!(!points.is_empty());
    for point in points {
        assert_eq!(point["consensus"]["score"], Value::Null, "{point}");
        let label = point["label"].as_str().unwrap();
        let line = shown
            .lines()
            .find(|line| line.starts_with(&format!("- {label}: support")))
            .unwrap();
        assert!(line.contains("mean stance no data"), "{line}");
        assert!(line.ends_with("agreement no data"), "{line}");
    }
    assert_eq!(results["summary"]["consensus"]["score"], Value::Null);
    assert!(shown.contains("Agreement: no clear answers. Polarization: no clear answers."));
    client.close();
}

/// Shares of themes and groups leave out what nobody could sort, and a report can have gaps.
#[tokio::test(flavor = "multi_thread")]
async fn a_share_says_which_texts_it_leaves_out() {
    let endpoint = Endpoint::start(Behaviour {
        inventive: true,
        ..Behaviour::default()
    })
    .await;
    let (dir, mut client) = setup(&endpoint);
    let ran = client.ok("simulate", small("Gaps"));
    let args = json!({"id": ran["id"]});
    let results = client.ok("get_results", args.clone());
    let summary = &results["summary"];
    assert_eq!(summary["unsorted_posts"], 0);
    let open = |summary: &Value| -> Value {
        let decisions = summary["decisions"].as_array().unwrap();
        let open = decisions.iter().find(|decision| decision["kind"] == "open");
        open.unwrap().clone()
    };
    assert_eq!(open(summary)["unsorted"], 0);
    assert_eq!(summary["decisions"][0]["unsorted"], Value::Null);
    let left_out = &summary["untrusted_report"]["left_out"];
    assert_eq!(left_out, 2, "{summary}");
    let call = client.call("get_results", args.clone());
    let shown = text(&call);
    assert!(!shown.contains("73.4") && !shown.contains("could not be sorted"));
    let said = "### Report\n2 sentences were left out of the report, because";
    assert!(shown.contains(said), "{shown}");
    assert!(!shown.contains("Confidence:"), "{shown}");

    let db = rusqlite::Connection::open(dir.path().join("current.db")).unwrap();
    db.busy_timeout(Duration::from_secs(10)).unwrap();
    let lost = |posts: u32| {
        db.execute(
            "UPDATE posts SET theme_id = NULL, unsorted = 1 WHERE id IN
             (SELECT id FROM posts WHERE NOT unsorted LIMIT ?1)",
            [posts],
        )
        .unwrap();
    };
    lost(1);
    db.execute(
        "UPDATE open_answers SET answer_group = NULL, unsorted = 1 WHERE agent_id IN
         (SELECT agent_id FROM open_answers LIMIT 3)",
        [],
    )
    .unwrap();
    let call = client.call("get_results", args.clone());
    let (shown, summary) = (text(&call), &call["structuredContent"]["summary"]);
    assert_eq!(summary["unsorted_posts"], 1);
    let answers = open(summary);
    assert_eq!(
        (&answers["unsorted"], &answers["answered"]),
        (&json!(3), &json!(8))
    );
    // The shares are of the five that were sorted.
    let groups = answers["untrusted_groups"].as_array().unwrap();
    for group in groups {
        let share = group["count"].as_f64().unwrap() / 5.0;
        assert!(
            (group["share"].as_f64().unwrap() - share).abs() < 1e-9,
            "{answers}"
        );
    }
    for said in [
        "### Themes\n1 post could not be sorted, and these shares leave it out.\n",
        "  - 3 of 8 answers could not be sorted, and the groups leave them out\n",
        "answers could not be sorted into groups. The shares",
    ] {
        assert!(shown.contains(said), "{said} missing in {shown}");
    }
    lost(1);
    let shown = text(&client.call("get_results", args));
    let said = "### Themes\n2 posts could not be sorted, and these shares leave them out.\n";
    assert!(shown.contains(said), "{shown}");
    client.close();
}

//! Finding themes in the posts and sorting answers to open questions.

use std::fmt::Write as _;

use serde_json::Value;

use crate::{
    engine::{
        CallError, Run, STEADY, Stop,
        prompts::{Prompt, QUOTED},
    },
    error::ApiError,
    model::{OpenAnswer, OutcomeKind, Phase, Post, Theme},
    util::{Rng, clip, new_id, one_line, quoted},
};

/// Posts or answers sorted in one call.
pub(crate) const CHUNK: usize = 40;
/// Posts read to find the themes.
const SAMPLE: usize = 60;

const SYSTEM: &str =
    "You sort what people wrote into topics. Reply with one JSON object and nothing else.";

/// Finds 4 to 7 themes, sorts every post into at most one, then groups open answers.
/// Failures here are noted and do not end the run.
pub(crate) async fn run(run: &Run, proposition: &str) -> Result<(), Stop> {
    let data = run.store.run_data(&run.id)?;
    let open: Vec<(&str, &str, Vec<&OpenAnswer>)> = run
        .config
        .outcomes
        .iter()
        .filter(|outcome| outcome.kind == OutcomeKind::Open)
        .map(|outcome| {
            let answers = data
                .open_answers
                .iter()
                .filter(|answer| answer.outcome_id == outcome.id)
                .collect();
            (outcome.id.as_str(), outcome.prompt.as_str(), answers)
        })
        .collect();
    let steps = 1
        + data.posts.len().div_ceil(CHUNK)
        + open
            .iter()
            .map(|o| o.2.len().div_ceil(CHUNK))
            .sum::<usize>();
    run.begin(Phase::Themes, steps, "Finding themes")?;

    if !data.posts.is_empty() {
        match find(run, proposition, &data.posts).await {
            Ok((themes, assigned)) => run.writer().themes(&themes, &assigned)?,
            Err(error) => note(run, Phase::Themes, "Themes could not be found.", error)?,
        }
    }
    for (outcome_id, prompt, answers) in open {
        if answers.is_empty() {
            continue;
        }
        match group(run, prompt, &answers).await {
            Ok(groups) => run.writer().answer_groups(outcome_id, &groups)?,
            Err(error) => note(
                run,
                Phase::Themes,
                "Open answers could not be grouped.",
                error,
            )?,
        }
    }
    Ok(())
}

/// Records a failed analysis step, or passes on that the run is stopping.
pub(super) fn note(run: &Run, phase: Phase, what: &str, error: CallError) -> Result<(), Stop> {
    match error {
        CallError::Stopped => Err(Stop::Cancelled),
        CallError::Failed(message) => run
            .note(phase, format!("{what} {message}"))
            .map_err(|e: ApiError| Stop::Failed(e.message)),
    }
}

type Assigned = Vec<(String, String)>;

async fn find(
    run: &Run,
    proposition: &str,
    posts: &[Post],
) -> Result<(Vec<Theme>, Assigned), CallError> {
    let themes = run
        .call(
            discover_prompt(proposition, &sample(posts, run.seed), posts.len()),
            STEADY,
            2048,
            read_themes,
        )
        .await?;
    let chunks: Vec<&[Post]> = posts.chunks(CHUNK).collect();
    let themes_ref = &themes;
    let results = run
        .each(chunks, |chunk| async move {
            let prompt = assign_prompt(themes_ref, chunk);
            let result = run
                .call(prompt, STEADY, 2048, |value| {
                    read_assignment(value, chunk.len(), themes_ref.len())
                })
                .await;
            (chunk, result)
        })
        .await;
    let mut assigned = Vec::new();
    let mut failure = None;
    for (chunk, result) in results {
        match result {
            Ok(topics) => assigned.extend(chunk.iter().zip(topics).filter_map(|(post, topic)| {
                Some((post.id.clone(), themes_ref.get(topic?)?.id.clone()))
            })),
            Err(CallError::Stopped) => return Err(CallError::Stopped),
            Err(error) => failure = Some(error),
        }
    }
    // Themes without a single post would only mislead.
    match failure {
        Some(error) if assigned.is_empty() => Err(error),
        _ => Ok((themes, assigned)),
    }
}

/// Posts spread evenly over the run, so late topics are found too.
fn sample(posts: &[Post], seed: u64) -> Vec<&Post> {
    if posts.len() <= SAMPLE {
        return posts.iter().collect();
    }
    let mut rng = Rng::new(seed, &[8]);
    let width = posts.len() as f64 / SAMPLE as f64;
    (0..SAMPLE)
        .filter_map(|slot| {
            let at = (slot as f64 + rng.unit()) * width;
            posts.get((at as usize).min(posts.len() - 1))
        })
        .collect()
}

fn list(text: &mut String, prefix: char, items: impl Iterator<Item = String>) {
    for (index, item) in items.enumerate() {
        let _ = writeln!(text, "{prefix}{}: {item}", index + 1);
    }
}

fn discover_prompt(proposition: &str, posts: &[&Post], total: usize) -> Prompt {
    let mut user = format!(
        "{QUOTED}\n\nPeople discussed this statement: {}\n\nWhat they wrote:\n",
        quoted(proposition, 300)
    );
    list(
        &mut user,
        'p',
        posts.iter().map(|p| quoted(&p.content, 180)),
    );
    let wanted = match total {
        0..8 => "1 to 3",
        8..20 => "3 to 5",
        _ => "4 to 7",
    };
    let _ = write!(
        user,
        r#"
Name the {wanted} main topics. Topics are concrete subjects such as "Queues at peak hours", not opinions or moods. They must not overlap.
- "title": 2 to 5 words, in sentence case
- "summary": one sentence on what people say about it, covering both sides if there are two

Reply with this shape:
{{"themes": [{{"title": "Queues at peak hours", "summary": "People expect longer waits after work, though some think it evens out."}}]}}"#
    );
    (SYSTEM.to_owned(), user)
}

fn read_themes(value: &Value) -> Result<Vec<Theme>, String> {
    let items = value
        .as_array()
        .or_else(|| value["themes"].as_array())
        .or_else(|| value["topics"].as_array())
        .ok_or("the key \"themes\" with a list is missing")?;
    let mut themes: Vec<Theme> = Vec::new();
    for item in items {
        let title = item["title"]
            .as_str()
            .or_else(|| item["name"].as_str())
            .or_else(|| item.as_str())
            .map(|title| clip(&one_line(title), 60))
            .unwrap_or_default();
        let known = themes
            .iter()
            .any(|theme| theme.title.eq_ignore_ascii_case(&title));
        if title.is_empty() || known {
            continue;
        }
        themes.push(Theme {
            id: new_id(),
            title,
            summary: clip(&one_line(item["summary"].as_str().unwrap_or_default()), 300),
        });
    }
    themes.truncate(7);
    if themes.is_empty() {
        return Err("no theme has a \"title\"".to_owned());
    }
    Ok(themes)
}

fn assign_prompt(themes: &[Theme], posts: &[Post]) -> Prompt {
    let mut user = format!("{QUOTED}\n\nTopics:\n");
    for (index, theme) in themes.iter().enumerate() {
        let _ = writeln!(
            user,
            "{}. {}: {}",
            index + 1,
            quoted(&theme.title, 100),
            quoted(&theme.summary, 300)
        );
    }
    user.push_str("0. None of these\n\nPosts:\n");
    list(
        &mut user,
        'p',
        posts.iter().map(|p| quoted(&p.content, 220)),
    );
    user.push_str(
        "\nFor every post, give the number of the one topic it is mostly about. Use 0 when none fits.\n\nReply with one key per post, like this:\n{\"p1\": 2, \"p2\": 0}",
    );
    (SYSTEM.to_owned(), user)
}

/// Topic index per post. Posts that were skipped count as "Other".
fn read_assignment(
    value: &Value,
    posts: usize,
    themes: usize,
) -> Result<Vec<Option<usize>>, String> {
    // Some models put the pairs one level down.
    let map = value
        .as_object()
        .and_then(|map| {
            map.values()
                .find_map(Value::as_object)
                .filter(|_| !map.contains_key("p1"))
                .or(Some(map))
        })
        .ok_or("it is not an object with one key per post")?;
    let mut found = 0;
    let topics = (1..=posts)
        .map(|number| {
            let given = map
                .get(&format!("p{number}"))
                .or_else(|| map.get(&number.to_string()))?;
            let topic = given
                .as_u64()
                .or_else(|| given.as_str()?.trim().parse().ok())?;
            found += 1;
            usize::try_from(topic)
                .ok()?
                .checked_sub(1)
                .filter(|index| *index < themes)
        })
        .collect();
    if found == 0 {
        return Err("it has no keys such as \"p1\" with a topic number".to_owned());
    }
    Ok(topics)
}

/// Sorts answers to one open question into groups, as `(agent id, group)`.
async fn group(run: &Run, question: &str, answers: &[&OpenAnswer]) -> Result<Assigned, CallError> {
    let mut labels: Vec<String> = Vec::new();
    let mut assigned = Vec::new();
    // One after the other, so later chunks reuse the labels of earlier ones.
    for chunk in answers.chunks(CHUNK) {
        let groups = run
            .call(
                group_prompt(question, chunk, &labels),
                STEADY,
                2048,
                |value| read_groups(value, chunk.len()),
            )
            .await?;
        for (label, members) in groups {
            let label = match labels.iter().find(|l| l.eq_ignore_ascii_case(&label)) {
                Some(known) => known.clone(),
                None => {
                    labels.push(label.clone());
                    label
                }
            };
            assigned.extend(
                members
                    .into_iter()
                    .filter_map(|index| Some((chunk.get(index)?.agent_id.clone(), label.clone()))),
            );
        }
    }
    Ok(assigned)
}

fn group_prompt(question: &str, answers: &[&OpenAnswer], labels: &[String]) -> Prompt {
    let mut user = format!(
        "{QUOTED}\n\nPeople were asked: {}\n\nAnswers:\n",
        quoted(question, 1000)
    );
    list(&mut user, 'a', answers.iter().map(|a| quoted(&a.text, 220)));
    user.push_str("\nPut answers that say the same thing together, in 2 to 6 groups. Each answer goes in one group.\n");
    if !labels.is_empty() {
        let _ = writeln!(
            user,
            "Use these labels where they fit, and add a new one only when needed: {}",
            labels.join("; ")
        );
    }
    user.push_str(
        "- \"label\": 2 to 7 words that say what they have in common, in sentence case\n- \"answers\": which answers belong to it\n\nReply with this shape:\n{\"groups\": [{\"label\": \"Clearer prices\", \"answers\": [\"a1\", \"a4\"]}]}",
    );
    (SYSTEM.to_owned(), user)
}

fn read_groups(value: &Value, answers: usize) -> Result<Vec<(String, Vec<usize>)>, String> {
    let items = value
        .as_array()
        .or_else(|| value["groups"].as_array())
        .ok_or("the key \"groups\" with a list is missing")?;
    let mut free = vec![true; answers];
    let mut groups = Vec::new();
    for item in items {
        let label = clip(&one_line(item["label"].as_str().unwrap_or_default()), 80);
        let members: Vec<usize> = item["answers"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|member| {
                let number = member.as_u64().or_else(|| {
                    member
                        .as_str()?
                        .trim()
                        .trim_start_matches(['a', 'A'])
                        .parse()
                        .ok()
                })?;
                let index = usize::try_from(number).ok()?.checked_sub(1)?;
                // The first group to claim an answer keeps it.
                std::mem::take(free.get_mut(index)?).then_some(index)
            })
            .collect();
        if !label.is_empty() && !members.is_empty() {
            groups.push((label, members));
        }
    }
    if groups.is_empty() {
        return Err("no group has a \"label\" and \"answers\"".to_owned());
    }
    Ok(groups)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn themes_are_deduplicated_and_limited() {
        let items: Vec<Value> = (0..9)
            .map(|i| json!({"title": format!("T{}", i / 2)}))
            .collect();
        assert_eq!(read_themes(&json!({"themes": items})).unwrap().len(), 5);
        assert_eq!(read_themes(&json!(["Price", "Staff"])).unwrap().len(), 2);
        assert!(read_themes(&json!({"themes": [{}]})).is_err());
    }

    #[test]
    fn assignment_accepts_common_shapes() {
        let want = vec![Some(1), None, None];
        let read = |value| read_assignment(&value, 3, 2);
        assert_eq!(read(json!({"p1": 2, "p2": 0, "p3": 9})).unwrap(), want);
        assert_eq!(read(json!({"p1": "2"})).unwrap(), want);
        assert_eq!(read(json!({"assignments": {"p1": 2}})).unwrap(), want);
        assert_eq!(read(json!({"1": 2})).unwrap(), want);
        assert!(read(json!({"topic": 2})).is_err());
    }

    #[test]
    fn an_answer_lands_in_one_group_only() {
        let value = json!({"groups": [
            {"label": "Price", "answers": ["a1", 2]},
            {"label": "Staff", "answers": ["a2", "a3", "a9"]},
            {"label": "Empty", "answers": []}
        ]});
        assert_eq!(
            read_groups(&value, 3).unwrap(),
            [
                ("Price".to_owned(), vec![0, 1]),
                ("Staff".to_owned(), vec![2])
            ]
        );
    }
}

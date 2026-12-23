//! Every prompt a run sends. Short and explicit, because small local models have to
//! follow them too.
//!
//! Agents are never told that this is a simulation, what is measured, how others voted
//! or how much engagement a post got. Opinion text comes before ratings, option order is
//! random per agent, and half the agents see the rating scales reversed.

use std::fmt::Write as _;

use super::{
    parse::{SENTIMENTS, STANCES, stance_label},
    population::Skeleton,
};
use crate::{
    model::{
        Agent, AgentState, Emotion, Event, Outcome, OutcomeKind, Post, Segment, SimulationConfig,
    },
    util::{Rng, clip, one_line},
};

/// Longest background passed to the model that writes the brief.
pub(crate) const MAX_CONTEXT: usize = 12_000;
/// Longest post in a feed.
const MAX_FEED_POST: usize = 280;

/// System and user text.
pub(crate) type Prompt = (String, String);

/// What every agent knows about the situation.
pub(super) struct Scene<'a> {
    pub config: &'a SimulationConfig,
    pub proposition: &'a str,
    pub brief: &'a str,
}

fn facts(config: &SimulationConfig) -> String {
    let mut text = String::new();
    for factor in &config.factors {
        let _ = write!(
            text,
            "- {}: {}",
            one_line(&factor.name),
            one_line(&factor.value)
        );
        if let Some(note) = factor
            .note
            .as_deref()
            .filter(|note| !note.trim().is_empty())
        {
            let _ = write!(text, " ({})", one_line(note));
        }
        text.push('\n');
    }
    text
}

pub(super) fn prepare(config: &SimulationConfig) -> Prompt {
    let mut user = format!("Question: {}\n", one_line(&config.question));
    if !config.context.trim().is_empty() {
        let _ = write!(
            user,
            "\nBackground:\n{}\n",
            clip(&config.context, MAX_CONTEXT)
        );
    }
    if !config.factors.is_empty() {
        let _ = write!(user, "\nFacts:\n{}", facts(config));
    }
    user.push_str(
        r#"
Write two things for people who have not heard about this yet.
- "brief": at most 110 words. What is happening, in plain words. Use only what is stated above. No opinion and no question.
- "proposition": one neutral sentence of at most 20 words that a person can support or oppose. If most people support it, the answer to the question is yes or positive. State one thing only. No negation and no loaded words.

Example for another topic:
{"brief": "The town library plans to close on Sundays and stay open until 9 pm on weekdays. The number of staff stays the same.", "proposition": "The library should close on Sundays and open longer on weekdays."}"#,
    );
    (
        "You write neutral briefing notes. Reply with one JSON object and nothing else.".to_owned(),
        user,
    )
}

fn group(segment: Option<&Segment>) -> String {
    match segment {
        Some(segment) if segment.description.trim().is_empty() => one_line(&segment.name),
        Some(segment) => format!(
            "{}. {}",
            one_line(&segment.name),
            one_line(&segment.description)
        ),
        None => "The general public who would come across this, from all walks of life.".to_owned(),
    }
}

pub(super) fn population(scene: &Scene<'_>, people: &[(usize, Skeleton)]) -> Prompt {
    let segment = people
        .first()
        .and_then(|(_, skeleton)| skeleton.segment)
        .and_then(|index| scene.config.population.segments.get(index));
    let mut user = format!(
        "Topic: {}\n{}\n\nGroup: {}\n\nDescribe {} different people from this group, one for each line:\n",
        one_line(&scene.config.question),
        scene.brief,
        group(segment),
        people.len()
    );
    for (line, (_, skeleton)) in people.iter().enumerate() {
        let (low, high) = skeleton.ages;
        let _ = writeln!(
            user,
            "{}. Age {low} to {high}. {}. First name starts with {}.",
            line + 1,
            skeleton.traits.join(". "),
            skeleton.initial
        );
    }
    user.push_str(
        r#"
Rules:
- Keep to the age range unless the group makes it impossible.
- "bio": at most 3 sentences about their daily life. Include one concrete limit or past experience that matters for the topic.
- Do not say whether they are for or against anything.
- Describe situations, not stereotypes. Vary jobs, places and homes.

Reply with this shape, one entry per line above:
{"people": [{"n": 1, "name": "First Last", "age": 41, "occupation": "job", "location": "town or area", "bio": "..."}]}"#,
    );
    (
        "You write short, realistic descriptions of ordinary people. Reply with one JSON object and nothing else."
            .to_owned(),
        user,
    )
}

fn persona(agent: &Agent, segment: Option<&Segment>) -> String {
    let mut text = format!(
        "You are {}, {} years old. Occupation: {}. You live in {}.\n",
        agent.name, agent.age, agent.occupation, agent.location
    );
    if !agent.bio.is_empty() {
        let _ = writeln!(text, "{}", agent.bio);
    }
    if let Some(segment) = segment {
        let _ = writeln!(text, "You belong to this group: {}", group(Some(segment)));
    }
    if !agent.traits.is_empty() {
        let _ = writeln!(text, "About you: {}.", agent.traits.join(". "));
    }
    text.push_str(
        "\nSpeak as this person, in the first person and in everyday words. People can be blunt, unsure, warm or not interested. All of that is fine. Do not sound like an advert or an assistant.\nReply with one JSON object and nothing else.",
    );
    text
}

/// One agent's fixed way of being asked: which way the scales run and in what order
/// options come. The same in every private answer, so answers can be compared.
struct Asking {
    reversed: bool,
    emotions: Vec<&'static str>,
    rng: Rng,
}

impl Asking {
    fn new(seed: u64, agent: usize) -> Self {
        let mut rng = Rng::new(seed, &[4, agent as u64]);
        let mut emotions: Vec<&str> = Emotion::ALL.iter().map(|e| e.as_str()).collect();
        rng.shuffle(&mut emotions);
        Self {
            // Exactly half, whatever the seed.
            reversed: (agent as u64 + seed) % 2 == 1,
            emotions,
            rng,
        }
    }

    fn scale<const N: usize>(&self, labels: [(&'static str, f64); N]) -> String {
        let mut labels = labels.map(|label| label.0);
        if self.reversed {
            labels.reverse();
        }
        labels.join(", ")
    }
}

fn situation(scene: &Scene<'_>, known: &[&Event], news: &[&Event]) -> String {
    let mut text = format!("What is happening:\n{}\n", scene.brief);
    if !scene.config.factors.is_empty() {
        let _ = write!(text, "\nFacts everyone knows:\n{}", facts(scene.config));
    }
    if !known.is_empty() {
        text.push_str("\nWhat has happened since:\n");
        for event in known {
            let _ = writeln!(text, "- {}", one_line(&event.content));
        }
    }
    if !news.is_empty() {
        text.push_str("\nNews you have just heard:\n");
        for event in news {
            let _ = writeln!(text, "- {}", one_line(&event.content));
        }
    }
    let _ = write!(text, "\nThe statement: \"{}\"\n", scene.proposition);
    text
}

/// What an agent remembers when asked again after the discussion.
pub(super) struct Memory<'a> {
    pub state: Option<&'a AgentState>,
    /// The agent's own posts, oldest first.
    pub said: Vec<&'a str>,
    /// Posts by others the agent read last, as author and text.
    pub heard: Vec<(&'a str, &'a str)>,
}

fn view_so_far(state: &AgentState) -> String {
    let position = match stance_label(state.stance) {
        "neutral" => "are neutral on",
        label => label,
    };
    format!(
        "Your view so far: you {position} the statement.{}",
        because(state)
    )
}

fn because(state: &AgentState) -> String {
    if state.reason.is_empty() {
        String::new()
    } else {
        format!(" Your reason: {}", clip(&one_line(&state.reason), 220))
    }
}

/// A private question: the first answer, the same again, or the final poll.
pub(super) fn private(
    scene: &Scene<'_>,
    agent: (usize, &Agent),
    segment: Option<&Segment>,
    seed: u64,
    events: &[&Event],
    memory: Option<&Memory<'_>>,
    ask_open: bool,
) -> Prompt {
    let mut asking = Asking::new(seed, agent.0);
    let mut user = situation(scene, events, &[]);
    if let Some(memory) = memory {
        if let Some(state) = memory.state {
            let _ = write!(user, "\n{}\n", view_so_far(state));
        }
        if !memory.said.is_empty() {
            user.push_str("\nYou said:\n");
            for text in &memory.said {
                let _ = writeln!(user, "- {}", clip(&one_line(text), 200));
            }
        }
        if !memory.heard.is_empty() {
            user.push_str("\nYou read, among others:\n");
            for (author, text) in &memory.heard {
                let _ = writeln!(user, "- {author}: {}", clip(&one_line(text), 200));
            }
        }
        user.push_str(
            "\nNow answer in private. No one else sees this. It is fine if your view is the same, and fine if it has moved.\n",
        );
    } else {
        user.push_str("\nAnswer in private with your own first reaction. No one else has said anything yet.\n");
    }

    let _ = write!(
        user,
        r#"Fill in these keys, in this order:
- "opinion": one to three sentences. What you honestly think, and the main reason.
- "stance": your position on the statement. One of: {}
- "sentiment": how it makes you feel. One of: {}
- "emotion": one of: {}
- "confidence": how sure you are. One of: low, medium, high
"#,
        asking.scale(STANCES),
        asking.scale(SENTIMENTS),
        asking.emotions.join(", ")
    );
    let mut example = format!(
        r#"{{"opinion": "I read it twice and talked it over at home.", "stance": "{}", "sentiment": "{}", "emotion": "{}", "confidence": "medium""#,
        STANCES[asking.rng.below(STANCES.len())].0,
        SENTIMENTS[asking.rng.below(SENTIMENTS.len())].0,
        asking.emotions[0],
    );
    for (index, outcome) in scene.config.outcomes.iter().enumerate() {
        if outcome.kind == OutcomeKind::Open && !ask_open {
            continue;
        }
        let key = format!("q{}", index + 1);
        let (line, sample) = question(outcome, &mut asking);
        let _ = writeln!(user, "- \"{key}\": {line}");
        let _ = write!(example, ", \"{key}\": {sample}");
    }
    let _ = write!(
        user,
        "\nExample of the format only. The values are random:\n{example}}}"
    );
    (persona(agent.1, segment), user)
}

/// The line that asks an outcome, and a random valid value for the example.
fn question(outcome: &Outcome, asking: &mut Asking) -> (String, String) {
    let prompt = one_line(&outcome.prompt);
    match outcome.kind {
        OutcomeKind::Choice => {
            let mut options: Vec<String> = outcome
                .options
                .iter()
                .map(|option| format!("{:?}", one_line(option)))
                .collect();
            asking.rng.shuffle(&mut options);
            let sample = options.first().cloned().unwrap_or_default();
            (
                format!("{prompt} Copy one of: {}", options.join(", ")),
                sample,
            )
        }
        OutcomeKind::Scale => {
            let (min, max) = outcome.range();
            let end = |value: f64, label: &Option<String>| match label.as_deref() {
                Some(label) if !label.trim().is_empty() => format!("{value} ({})", one_line(label)),
                _ => value.to_string(),
            };
            let (low, high) = (end(min, &outcome.min_label), end(max, &outcome.max_label));
            let sample = (min + asking.rng.unit() * (max - min))
                .round()
                .clamp(min, max);
            (
                format!("{prompt} A number from {low} to {high}"),
                sample.to_string(),
            )
        }
        OutcomeKind::Open => (
            format!("{prompt} One or two sentences."),
            "\"In your own words.\"".to_owned(),
        ),
    }
}

/// One post as an agent sees it.
pub(super) struct FeedItem<'a> {
    pub author: &'a str,
    pub occupation: &'a str,
    /// Name of the person it answers. `you` when it answers the reader.
    pub answers: Option<&'a str>,
    pub post: &'a Post,
}

/// What a round's prompt is made of.
pub(super) struct Turn<'a> {
    pub round: u32,
    pub known: Vec<&'a Event>,
    pub news: Vec<&'a Event>,
    pub state: Option<&'a AgentState>,
    pub said: Vec<&'a str>,
    pub feed: Vec<FeedItem<'a>>,
}

pub(super) fn round(
    scene: &Scene<'_>,
    agent: (usize, &Agent),
    segment: Option<&Segment>,
    seed: u64,
    turn: &Turn<'_>,
) -> Prompt {
    let asking = Asking::new(seed, agent.0);
    let mut rng = Rng::new(seed, &[5, u64::from(turn.round), agent.0 as u64]);
    let mut user = situation(scene, &turn.known, &turn.news);
    if let Some(state) = turn.state {
        let _ = write!(user, "\n{}\n", view_so_far(state));
    }
    if !turn.said.is_empty() {
        user.push_str("\nYou wrote earlier:\n");
        for text in &turn.said {
            let _ = writeln!(user, "- {}", clip(&one_line(text), 160));
        }
    }
    if turn.feed.is_empty() {
        user.push_str("\nNo one else has written anything yet.\n");
    } else {
        user.push_str("\nPosts from other people:\n");
        for (index, item) in turn.feed.iter().enumerate() {
            let answers = item
                .answers
                .map(|name| format!(", answering {name}"))
                .unwrap_or_default();
            let _ = writeln!(
                user,
                "p{} {} ({}){answers}: \"{}\"",
                index + 1,
                item.author,
                clip(item.occupation, 40),
                clip(&one_line(&item.post.content), MAX_FEED_POST)
            );
        }
    }

    let mut actions = vec![
        ("post", "write something new"),
        ("pass", "read and move on"),
    ];
    if !turn.feed.is_empty() {
        actions.extend([
            ("reply", "answer one post above"),
            ("agree", "mark one post above, without writing"),
            ("disagree", "mark one post above, without writing"),
        ]);
    }
    rng.shuffle(&mut actions);
    user.push_str(
        "\nDo the one thing you would naturally do now. All of these are equally normal:\n",
    );
    for (name, meaning) in &actions {
        let _ = writeln!(user, "- {name}: {meaning}");
    }
    let names: Vec<&str> = actions.iter().map(|action| action.0).collect();
    let sample = names[0];
    let (target, text) = match sample {
        "reply" => ("p1", "Same here, my shift starts before it opens."),
        "agree" | "disagree" => ("p1", ""),
        "post" => ("", "Has anyone asked how this works in winter?"),
        _ => ("", ""),
    };
    let _ = write!(
        user,
        r#"
Fill in these keys, in this order:
- "thought": one short private sentence
- "action": one of: {}
- "target": the post you answer or mark, such as "p2". Empty otherwise
- "text": what you write, one to three sentences. Empty unless you post or reply
- "stance": your position on the statement now. One of: {}
- "reason": if your position moved, the specific new thing that moved it. If not, why it stays
- "sentiment": one of: {}
- "emotion": one of: {}

Example of the format only. The values are random:
{{"thought": "I should keep this short.", "action": "{sample}", "target": "{target}", "text": "{text}", "stance": "{}", "reason": "One detail I had not thought about.", "sentiment": "{}", "emotion": "{}"}}"#,
        names.join(", "),
        asking.scale(STANCES),
        asking.scale(SENTIMENTS),
        asking.emotions.join(", "),
        STANCES[rng.below(STANCES.len())].0,
        SENTIMENTS[rng.below(SENTIMENTS.len())].0,
        asking.emotions[rng.below(asking.emotions.len())],
    );
    (persona(agent.1, segment), user)
}

/// Asks for segments that fit a question.
pub(crate) fn suggest_segments(
    question: &str,
    context: &str,
    audience: &str,
    count: Option<u32>,
) -> Prompt {
    let mut user = format!("Question: {}\n", one_line(question));
    if !context.trim().is_empty() {
        let _ = write!(user, "\nBackground:\n{}\n", clip(context, MAX_CONTEXT));
    }
    if !audience.trim().is_empty() {
        let _ = write!(user, "\nWho should be asked: {}\n", one_line(audience));
    }
    let count = count.map_or_else(|| "3 to 5".to_owned(), |count| count.to_string());
    let _ = write!(
        user,
        r#"
Split the people this touches into {count} groups that are likely to see it differently because their situations differ.
- "name": 2 to 5 words, in sentence case
- "description": one sentence on their situation. Do not say what they think of it.
- "share": percent of all people. The shares add up to 100.

Reply with this shape:
{{"segments": [{{"name": "Night shift workers", "description": "Work evenings and nights and rely on late opening hours.", "share": 30}}]}}"#
    );
    (
        "You plan balanced studies of public opinion. Reply with one JSON object and nothing else."
            .to_owned(),
        user,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::network::tests::agent;
    use crate::model::{Action, Factor, PostKind, Stage};
    use std::collections::BTreeMap;

    fn config() -> SimulationConfig {
        SimulationConfig {
            question: "Will it land?".into(),
            factors: vec![Factor {
                name: "Price".into(),
                value: "$49".into(),
                ..Factor::default()
            }],
            outcomes: vec![
                Outcome {
                    prompt: "What will you do?".into(),
                    options: ["Stay", "Leave", "Wait"].map(String::from).to_vec(),
                    ..Outcome::default()
                },
                Outcome {
                    kind: OutcomeKind::Open,
                    prompt: "What would help?".into(),
                    ..Outcome::default()
                },
            ],
            ..SimulationConfig::default()
        }
    }

    #[test]
    fn option_order_varies_and_scales_flip_for_half() {
        let config = config();
        let scene = Scene {
            config: &config,
            proposition: "The price is fair.",
            brief: "Prices go up.",
        };
        let texts: Vec<String> = (0..12)
            .map(|i| private(&scene, (i, &agent(i, "")), None, 9, &[], None, false).1)
            .collect();
        let flipped = texts
            .iter()
            .filter(|t| t.contains("One of: strongly support, support"))
            .count();
        assert_eq!(flipped, 6);
        let first = |option| {
            texts
                .iter()
                .filter(|t| t.contains(&format!("Copy one of: \"{option}\"")))
                .count()
        };
        assert!(first("Stay") < 12 && first("Leave") > 0 && first("Wait") > 0);
        assert!(texts[0].contains("- Price: $49"));
        assert!(!texts[0].contains("What would help?"));
        let last = private(&scene, (0, &agent(0, "")), None, 9, &[], None, true).1;
        assert!(last.contains("\"q2\": What would help?"));
        // Asked twice, the question is word for word the same.
        assert_eq!(
            texts[3],
            private(&scene, (3, &agent(3, "")), None, 9, &[], None, false).1
        );
    }

    #[test]
    fn rounds_never_reveal_others_views_or_engagement() {
        let config = config();
        let scene = Scene {
            config: &config,
            proposition: "The price is fair.",
            brief: "Prices go up.",
        };
        let state = AgentState {
            agent_id: "a0".into(),
            stage: Stage::Baseline,
            round: 0,
            stance: -0.33,
            sentiment: 0.0,
            emotion: Emotion::Curious,
            confidence: 0.5,
            action: Action::Post,
            answers: BTreeMap::new(),
            reason: "It is a lot for me.".into(),
            kept_stance: false,
        };
        let post = Post {
            id: "uuid-1".into(),
            seq: 1,
            round: 0,
            agent_id: "a1".into(),
            kind: PostKind::Post,
            parent_id: None,
            content: "Fine by me.".into(),
            theme_id: None,
        };
        let turn = Turn {
            round: 1,
            known: vec![],
            news: vec![],
            state: Some(&state),
            said: vec![],
            feed: vec![FeedItem {
                author: "Agent 1",
                occupation: "Clerk",
                answers: None,
                post: &post,
            }],
        };
        let (system, user) = round(&scene, (0, &agent(0, "")), None, 1, &turn);
        assert!(user.contains("p1 Agent 1 (Clerk): \"Fine by me.\""));
        assert!(user.contains("you slightly oppose the statement. Your reason: It is a lot"));
        for word in ["uuid-1", "%", "likes", "votes"] {
            assert!(!user.contains(word), "{word}");
        }
        for word in ["simulat", "survey", "measure", "stubborn"] {
            assert!(!system.contains(word) && !user.contains(word), "{word}");
        }
    }
}

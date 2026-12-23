//! One round of the discussion: who is online, what they read, and what they do.

use std::collections::{BTreeMap, HashSet};

use serde_json::Value;

use super::{
    ANSWER, Run, Step,
    calls::CallError,
    estimate::active_in_round,
    feed, parse,
    prompts::{self, Asked, Example, Scene, Turn},
    reading::{Open, gap, has_any, still_open},
    society::Society,
};
use crate::{
    metrics,
    model::{
        Action, Agent, AgentState, Emotion, Issue, Phase, Post, PostKind, Reaction, ReactionKind,
        Stage,
    },
    providers::json::{Gap, Reading, Wanted},
    storage::StepRecord,
    util::{Rng, new_id},
};

impl Run {
    /// One discussion round. Everyone acts on the same snapshot.
    pub(super) async fn discuss(
        &self,
        scene: &Scene<'_>,
        society: &mut Society,
        round: u32,
    ) -> Step<()> {
        let active = self.active_agents(&society.agents, round);
        let message = format!("Round {round} of {}", self.config.rounds);
        self.begin(Phase::Rounds, active.len(), &message)?;

        let turns = self.take_turns(scene, society, &active, round).await;
        let (mut record, heard) = read_turns(society, round, turns);
        // People who were not online keep their view. When the run is stopping, agents
        // that were not reached are left out instead.
        if !self.stop.is_cancelled() {
            record.states.extend(idle(society, &active, round));
        }
        self.save(|writer| writer.step(&record)).await?;
        society.absorb(&record);
        for (index, feed) in heard {
            society.read(index, feed, round, &self.config);
        }
        if !self.stop.is_cancelled() {
            self.live().progress.round = round;
        }
        self.checkpoint()
    }

    /// Shows everyone who is online their feed, and asks what they do.
    async fn take_turns(
        &self,
        scene: &Scene<'_>,
        society: &Society,
        active: &[usize],
        round: u32,
    ) -> Vec<Taken> {
        let data = society.engagement();
        let talk = &feed::Conversation {
            posts: &society.posts,
            received: metrics::received(&data),
            round,
        };
        self.each(active.to_vec(), |index| async move {
            let agent = &society.agents[index];
            let mut rng = Rng::new(self.seed, &[6, u64::from(round), index as u64]);
            let nobody = HashSet::new();
            let posts = feed::build(
                talk,
                &feed::Reader {
                    id: &agent.id,
                    follows: society.follows.get(&agent.id).unwrap_or(&nobody),
                    seen: &society.seen[index],
                },
                &mut rng,
            );
            let (known, news) = society.events(index, round, &self.config);
            let turn = Turn {
                round,
                known,
                news,
                state: society.states[index].as_ref(),
                said: society.said(index, 2),
                feed: posts.iter().map(|post| society.item(index, post)).collect(),
            };
            let marked: Vec<bool> = turn.feed.iter().map(|item| item.marked).collect();
            let Asked {
                prompt,
                example,
                allowed,
            } = prompts::round(scene, (index, agent), self.segment(agent), self.seed, &turn);
            let read = |value: &Value, wanted| read_turn(value, wanted, &marked, &allowed);
            let answer = self
                .call_until_clear(prompt, self.config.temperature, ANSWER, read)
                .await
                .map(|answer| {
                    let copied = answer.repeats(&example);
                    (answer, copied)
                });
            Taken {
                index,
                feed: posts.iter().map(|post| post.id.clone()).collect(),
                answer,
            }
        })
        .await
    }

    /// Who is online: everyone when there is news, otherwise a fixed number drawn by
    /// talkativeness.
    fn active_agents(&self, agents: &[Agent], round: u32) -> Vec<usize> {
        let count = active_in_round(&self.config, round, agents.len());
        if count == agents.len() {
            return (0..count).collect();
        }
        let mut rng = Rng::new(self.seed, &[7, u64::from(round)]);
        draw_active(agents, count, &mut rng)
    }
}

/// The turn of one agent.
struct Taken {
    index: usize,
    /// Ids of the posts shown, in their order.
    feed: Vec<String>,
    /// What the agent did, and whether it is the example from the prompt.
    answer: Result<(TurnAnswer, bool), CallError>,
}

/// Turns what everyone did into what is stored, with the feeds that were read.
fn read_turns(
    society: &Society,
    round: u32,
    turns: Vec<Taken>,
) -> (StepRecord, Vec<(usize, Vec<String>)>) {
    let mut record = StepRecord::default();
    let mut heard = Vec::new();
    for Taken {
        index,
        feed,
        answer,
    } in turns
    {
        let agent_id = society.agents[index].id.clone();
        let previous = society.states[index].as_ref();
        let (turn, copied_example) = match answer {
            Ok(turn) => turn,
            Err(CallError::Stopped) => continue,
            Err(CallError::Failed(failure)) => {
                record.issues.push(Issue {
                    phase: Phase::Rounds,
                    round: Some(round),
                    agent_id: Some(agent_id),
                    message: failure.message,
                    remote_text: failure.remote,
                });
                if let Some(previous) = previous {
                    record.states.push(carried(previous, round, Action::Failed));
                }
                continue;
            }
        };
        let target = turn.target.and_then(|at| feed.get(at)).cloned();
        act(
            &mut record,
            society.posts.len(),
            &agent_id,
            round,
            &turn,
            target,
        );
        if let Some(state) = turn.into_state(agent_id, round, previous) {
            record.states.push(AgentState {
                copied_example,
                ..state
            });
        }
        heard.push((index, feed));
    }
    (record, heard)
}

/// Adds the post or the reaction of a turn. `before` is the number of posts before the
/// round, and `target` the id of the post that the turn is about.
fn act(
    record: &mut StepRecord,
    before: usize,
    agent_id: &str,
    round: u32,
    turn: &TurnAnswer,
    target: Option<String>,
) {
    let (kind, parent_id) = match turn.action {
        Action::Post => (PostKind::Post, None),
        Action::Reply => (PostKind::Reply, target),
        Action::Agree | Action::Disagree => {
            record.reactions.extend(target.map(|post_id| Reaction {
                agent_id: agent_id.to_owned(),
                post_id,
                round,
                kind: if turn.action == Action::Agree {
                    ReactionKind::Agree
                } else {
                    ReactionKind::Disagree
                },
            }));
            return;
        }
        Action::Pass | Action::Idle | Action::Failed => return,
    };
    record.posts.push(Post {
        id: new_id(),
        seq: (before + record.posts.len() + 1) as u32,
        round,
        agent_id: agent_id.to_owned(),
        kind,
        parent_id,
        content: turn.text.clone(),
        theme_id: None,
    });
}

/// The unchanged views of everyone who was not online.
fn idle(society: &Society, active: &[usize], round: u32) -> Vec<AgentState> {
    (society.states.iter().enumerate())
        .filter(|(index, _)| !active.contains(index))
        .filter_map(|(_, previous)| Some(carried(previous.as_ref()?, round, Action::Idle)))
        .collect()
}

/// Draws who is online. Talkative people come more often, quiet ones still turn up.
fn draw_active(agents: &[Agent], count: usize, rng: &mut Rng) -> Vec<usize> {
    let mut weights: Vec<f64> = agents.iter().map(|a| a.activity.max(0.05)).collect();
    let mut active = Vec::with_capacity(count);
    while active.len() < count {
        let Some(index) = rng.weighted(&weights) else {
            break;
        };
        if let Some(weight) = weights.get_mut(index) {
            *weight = 0.0;
        }
        active.push(index);
    }
    active.sort_unstable();
    active
}

fn carried(previous: &AgentState, round: u32, action: Action) -> AgentState {
    AgentState {
        stage: Stage::Round,
        round,
        action,
        answers: Default::default(),
        kept_stance: false,
        unclear: Vec::new(),
        copied_example: false,
        ..previous.clone()
    }
}

/// What an agent did in a round, after reading.
#[derive(Debug, PartialEq)]
struct TurnAnswer {
    action: Action,
    /// Position in the feed.
    target: Option<usize>,
    text: String,
    stance: Option<f64>,
    reason: String,
    sentiment: Option<f64>,
    emotion: Option<Emotion>,
    unclear: Open,
}

/// Reads a turn. `marked` says which posts of the feed the agent reacted to before.
fn read_turn(
    value: &Value,
    wanted: Wanted,
    marked: &[bool],
    allowed: &BTreeMap<String, String>,
) -> Result<TurnAnswer, String> {
    let text = parse::text(&value["text"]).unwrap_or_default();
    let stance = parse::stance(&value["stance"]);
    let sentiment = parse::sentiment(&value["sentiment"]);
    let emotion = parse::emotion(&value["emotion"]);
    let named = value["action"].as_str().map(|a| a.trim().to_lowercase());
    let usable = match wanted {
        Wanted::All => named.is_some() || stance.is_some() || !text.is_empty(),
        Wanted::Open => has_any(value, allowed),
    };
    if !usable {
        return Err("the keys \"action\" and \"stance\" are missing".to_owned());
    }
    let target = target(&value["target"]).filter(|at| *at < marked.len());
    // A post counts one reaction per person.
    let fresh = target
        .and_then(|at| marked.get(at))
        .is_some_and(|marked| !marked);
    let action = match named.as_deref() {
        Some("reply" | "comment" | "answer") if text.is_empty() => Action::Pass,
        // A reply to nothing still says something.
        Some("reply" | "comment" | "answer") if target.is_none() => Action::Post,
        Some("reply" | "comment" | "answer") => Action::Reply,
        Some("agree" | "like") if fresh => Action::Agree,
        Some("disagree" | "dislike") if fresh => Action::Disagree,
        Some("agree" | "like" | "disagree" | "dislike" | "pass") => Action::Pass,
        _ if text.is_empty() => Action::Pass,
        _ => Action::Post,
    };
    let mut unclear = allowed.clone();
    for (key, clear) in [
        ("stance", stance.is_some()),
        ("sentiment", sentiment.is_some()),
        ("emotion", emotion.is_some()),
    ] {
        if clear {
            unclear.remove(key);
        }
    }
    Ok(TurnAnswer {
        action,
        target,
        text,
        stance,
        reason: parse::text(&value["reason"]).unwrap_or_default(),
        sentiment,
        emotion,
        unclear,
    })
}

impl Reading for TurnAnswer {
    fn unclear(&self) -> Option<Gap> {
        gap(&self.unclear)
    }

    fn join(mut self, second: Self) -> Self {
        self.unclear = still_open(self.unclear, &second.unclear);
        self.stance = self.stance.or(second.stance);
        self.sentiment = self.sentiment.or(second.sentiment);
        self.emotion = self.emotion.or(second.emotion);
        if self.reason.is_empty() {
            self.reason = second.reason;
        }
        self
    }
}

/// Reads `p3`, `"P3"`, `3` or `post 3` as position 2.
fn target(value: &Value) -> Option<usize> {
    let number = value.as_u64().or_else(|| {
        let digits: String = value
            .as_str()?
            .chars()
            .skip_while(|c| !c.is_ascii_digit())
            .take_while(char::is_ascii_digit)
            .collect();
        digits.parse().ok()
    })?;
    usize::try_from(number).ok()?.checked_sub(1)
}

impl TurnAnswer {
    /// Whether this is the example from the prompt, sent back.
    fn repeats(&self, example: &Example) -> bool {
        let closed = self.stance == Some(example.stance)
            && self.sentiment == Some(example.sentiment)
            && self.emotion == example.emotion;
        (!example.text.is_empty() && self.text == example.text)
            || (closed && self.reason == example.reason)
    }

    /// The new view. A changed stance needs a reason, otherwise the old one stands. An
    /// agent without an earlier view gets one only when something of it is clear.
    fn into_state(
        self,
        agent_id: String,
        round: u32,
        previous: Option<&AgentState>,
    ) -> Option<AgentState> {
        let says = self.stance.is_some() || self.sentiment.is_some() || self.emotion.is_some();
        if previous.is_none() && !says {
            return None;
        }
        let before = previous.and_then(|state| state.stance);
        let mut stance = self.stance.or(before);
        let mut kept_stance = false;
        if let (Some(new), Some(old)) = (stance, before)
            && (new - old).abs() > 0.01
            && self.reason.is_empty()
        {
            stance = before;
            kept_stance = true;
        }
        Some(AgentState {
            agent_id,
            stage: Stage::Round,
            round,
            stance,
            sentiment: self
                .sentiment
                .or(previous.and_then(|state| state.sentiment)),
            emotion: self.emotion.or(previous.and_then(|state| state.emotion)),
            confidence: previous.and_then(|state| state.confidence),
            action: self.action,
            answers: Default::default(),
            reason: if self.reason.is_empty() {
                previous
                    .map(|state| state.reason.clone())
                    .unwrap_or_default()
            } else {
                self.reason
            },
            kept_stance,
            unclear: self.unclear.into_keys().collect(),
            copied_example: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{super::reading::tests::allowed, *};
    use serde_json::json;

    fn read(value: Value) -> TurnAnswer {
        read_turn(&value, Wanted::All, &[false; 3], &BTreeMap::new()).unwrap()
    }

    #[test]
    fn turns_fall_back_sensibly() {
        let action = |value: Value| read(value).action;
        assert_eq!(
            action(json!({"action": "Reply", "target": "p2", "text": "No."})),
            Action::Reply
        );
        // A target that was never shown.
        assert_eq!(
            action(json!({"action": "reply", "target": "p9", "text": "No."})),
            Action::Post
        );
        assert_eq!(
            action(json!({"action": "agree", "target": "p9"})),
            Action::Pass
        );
        assert_eq!(
            action(json!({"action": "agree", "target": 3})),
            Action::Agree
        );
        assert_eq!(action(json!({"action": "post", "text": ""})), Action::Pass);
        assert_eq!(
            action(json!({"action": "shout", "text": "Hey"})),
            Action::Post
        );
        assert_eq!(action(json!({"stance": "support"})), Action::Pass);
        assert!(
            read_turn(
                &json!({"thought": "hm"}),
                Wanted::All,
                &[false; 3],
                &BTreeMap::new()
            )
            .is_err()
        );
        assert_eq!(target(&json!("post 3")), Some(2));
        assert_eq!(target(&json!("p0")), None);
    }

    #[test]
    fn a_post_takes_one_reaction_from_each_person() {
        let turn = |value: Value| {
            read_turn(&value, Wanted::All, &[true, false], &BTreeMap::new()).unwrap()
        };
        for kind in ["agree", "disagree"] {
            let again = turn(json!({"action": kind, "target": "p1"}));
            assert_eq!(again.action, Action::Pass);
            let first = turn(json!({"action": kind, "target": "p2"}));
            assert_ne!(first.action, Action::Pass);
        }
        // Answering it again is fine.
        let reply = turn(json!({"action": "reply", "target": "p1", "text": "Still."}));
        assert_eq!(reply.action, Action::Reply);
    }

    #[test]
    fn talkative_people_are_online_more_often() {
        let agents: Vec<Agent> = (0..20)
            .map(|i| Agent {
                id: i.to_string(),
                name: String::new(),
                age: 40,
                occupation: String::new(),
                location: String::new(),
                traits: Vec::new(),
                bio: String::new(),
                influence: 0.5,
                activity: if i < 10 { 0.1 } else { 0.9 },
                segment_id: None,
            })
            .collect();
        let mut quiet = 0;
        for round in 0..300 {
            let active = draw_active(&agents, 6, &mut Rng::new(1, &[7, round]));
            assert_eq!(active.len(), 6);
            quiet += active.iter().filter(|index| **index < 10).count();
        }
        // An even draw would give 900 of 1800.
        assert!((100..400).contains(&quiet), "{quiet}");
    }

    #[test]
    fn stance_moves_only_with_a_reason() {
        let before = read(json!({"stance": "oppose", "reason": "Costs."}))
            .into_state("a".into(), 1, None)
            .unwrap();
        assert_eq!((before.stance, before.kept_stance), (Some(-0.67), false));

        let unexplained = read(json!({"stance": "support", "reason": "", "sentiment": "positive"}))
            .into_state("a".into(), 2, Some(&before))
            .unwrap();
        assert_eq!(
            (unexplained.stance, unexplained.kept_stance),
            (Some(-0.67), true)
        );
        assert_eq!(unexplained.sentiment, Some(0.5));
        assert_eq!(unexplained.reason, "Costs.");

        let explained = read(json!({"stance": "support", "reason": "They dropped the fee."}))
            .into_state("a".into(), 2, Some(&before))
            .unwrap();
        assert_eq!(
            (explained.stance, explained.kept_stance),
            (Some(0.67), false)
        );

        let silent = read(json!({"action": "pass"}))
            .into_state("a".into(), 2, Some(&before))
            .unwrap();
        assert_eq!((silent.stance, silent.kept_stance), (Some(-0.67), false));
        assert!(
            read(json!({"action": "pass"}))
                .into_state("a".into(), 2, None)
                .is_none()
        );
    }

    #[test]
    fn a_turn_without_a_position_keeps_what_else_was_said() {
        let turn = |value: Value| read(value).into_state("a".into(), 1, None);
        let moody = turn(json!({"action": "pass", "sentiment": "negative"})).unwrap();
        assert_eq!((moody.stance, moody.sentiment), (None, Some(-0.5)));
        assert!(turn(json!({"action": "pass"})).is_none());
        // A first clear position after an unclear one is no change that needs a reason.
        let first = json!({"action": "pass", "stance": "support"});
        let now = read(first).into_state("a".into(), 2, Some(&moody)).unwrap();
        assert_eq!((now.stance, now.kept_stance), (Some(0.67), false));
        assert_eq!(now.sentiment, Some(-0.5));
    }

    #[test]
    fn a_second_turn_fills_gaps_and_changes_nothing_else() {
        let keys = allowed(&["stance", "sentiment", "emotion"]);
        let read = |value: &Value, wanted| read_turn(value, wanted, &[false; 3], &keys);
        let first = read(
            &json!({"action": "reply", "target": "p2", "text": "No.", "stance": "oppose",
                    "reason": "Costs.", "sentiment": "7", "emotion": "angry"}),
            Wanted::All,
        )
        .unwrap();
        assert_eq!(Reading::unclear(&first).unwrap().keys, ["sentiment"]);
        let second = read(
            &json!({"action": "pass", "text": "Other.", "stance": "support", "reason": "New.",
                    "sentiment": "negative", "emotion": "hopeful"}),
            Wanted::Open,
        )
        .unwrap();
        let joined = first.join(second);
        assert_eq!(
            (joined.action, joined.target, joined.text.as_str()),
            (Action::Reply, Some(1), "No.")
        );
        assert_eq!(
            (joined.stance, joined.reason.as_str()),
            (Some(-0.67), "Costs.")
        );
        assert_eq!(joined.sentiment, Some(-0.5));
        assert_eq!(joined.emotion, Some(Emotion::Angry));
        assert!(joined.unclear.is_empty());
        // A mood that was clear stays as well.
        let mood = |value: Value, wanted| read(&value, wanted).unwrap();
        let clear = mood(
            json!({"action": "pass", "stance": "?", "sentiment": "positive"}),
            Wanted::All,
        );
        let other = mood(
            json!({"stance": "oppose", "sentiment": "negative"}),
            Wanted::Open,
        );
        let joined = clear.join(other);
        assert_eq!((joined.stance, joined.sentiment), (Some(-0.67), Some(0.5)));
        assert!(read(&json!({"sentiment": "mixed"}), Wanted::Open).is_ok());
        assert!(read(&json!({"text": "Hi"}), Wanted::Open).is_err());
    }
}

//! Parts against the whole: a page, a person and the newest frames say what the whole run says.

use std::{collections::HashMap, time::Instant};

use super::*;
use crate::{
    api::types::{Graph, GraphRequest},
    core::{Core, CoreOptions},
    error::ErrorCode,
    metrics::{self, Received},
    model::{Post, PostKind, Stage},
};

/// Lookups for turning posts into views.
struct Poster<'a> {
    agents: HashMap<&'a str, &'a Agent>,
    posts: HashMap<&'a str, &'a Post>,
    received: HashMap<&'a str, Received>,
    stances: HashMap<(&'a str, u32), Option<f64>>,
}

impl<'a> Poster<'a> {
    fn new(data: &'a RunData) -> Self {
        Self {
            agents: data.agents.iter().map(|a| (a.id.as_str(), a)).collect(),
            posts: data.posts.iter().map(|p| (p.id.as_str(), p)).collect(),
            received: metrics::received(data),
            stances: data
                .states
                .iter()
                .filter(|state| matches!(state.stage, Stage::Baseline | Stage::Round))
                .map(|state| ((state.agent_id.as_str(), state.round), state.stance))
                .collect(),
        }
    }

    fn name(&self, agent: &str) -> String {
        self.agents
            .get(agent)
            .map_or_else(String::new, |agent| agent.name.clone())
    }

    fn view(&self, post: &Post) -> PostView {
        let agent = self.agents.get(post.agent_id.as_str());
        let got = self
            .received
            .get(post.id.as_str())
            .copied()
            .unwrap_or_default();
        PostView {
            agent_name: self.name(&post.agent_id),
            occupation: agent.map_or_else(String::new, |agent| agent.occupation.clone()),
            segment_id: agent.and_then(|agent| agent.segment_id.clone()),
            stance: self
                .stances
                .get(&(post.agent_id.as_str(), post.round))
                .copied()
                .flatten(),
            parent: post
                .parent_id
                .as_deref()
                .and_then(|id| self.posts.get(id))
                .map(|parent| ParentPost {
                    id: parent.id.clone(),
                    agent_id: parent.agent_id.clone(),
                    agent_name: self.name(&parent.agent_id),
                    excerpt: clip(&parent.content, 140),
                }),
            replies: got.replies,
            agrees: got.agrees,
            disagrees: got.disagrees,
            post: post.clone(),
        }
    }
}

fn posts(data: &RunData, request: &PostsRequest) -> PostList {
    let matches = |post: &&Post| {
        request.round.is_none_or(|round| post.round == round)
            && request
                .agent_id
                .as_ref()
                .is_none_or(|agent| post.agent_id == *agent)
            && request.kind.is_none_or(|kind: PostKind| post.kind == kind)
            && request.theme_id.as_deref().is_none_or(|theme| {
                if theme == "other" {
                    post.theme_id.is_none()
                } else {
                    post.theme_id.as_deref() == Some(theme)
                }
            })
    };
    let found: Vec<&Post> = data.posts.iter().filter(matches).collect();
    let poster = Poster::new(data);
    PostList {
        total: found.len() as u32,
        posts: found
            .into_iter()
            .skip(request.offset.unwrap_or(0) as usize)
            .take(request.limit.unwrap_or(DEFAULT_LIMIT).min(MAX_LIMIT) as usize)
            .map(|post| poster.view(post))
            .collect(),
    }
}

fn agent(data: &RunData, id: &str) -> Result<AgentDetail, ApiError> {
    let agent = data
        .agents
        .iter()
        .find(|agent| agent.id == id)
        .ok_or_else(|| ApiError::not_found("agent"))?;
    let poster = Poster::new(data);
    let link = |id: &String| AgentRef {
        id: id.clone(),
        name: poster.name(id),
    };
    Ok(AgentDetail {
        segment_name: agent.segment_id.as_ref().and_then(|id| {
            let segments = &data.config.population.segments;
            Some(segments.iter().find(|s| s.id == *id)?.name.clone())
        }),
        trajectory: data
            .states
            .iter()
            .filter(|state| state.agent_id == id && state.stage != Stage::Stability)
            .cloned()
            .collect(),
        posts: data
            .posts
            .iter()
            .filter(|post| post.agent_id == id)
            .map(|post| poster.view(post))
            .collect(),
        open_answers: data
            .config
            .outcomes
            .iter()
            .filter_map(|outcome| {
                let answer = data
                    .open_answers
                    .iter()
                    .find(|a| a.agent_id == id && a.outcome_id == outcome.id)?;
                Some(AgentOpenAnswer {
                    outcome_id: outcome.id.clone(),
                    prompt: outcome.prompt.clone(),
                    text: answer.text.clone(),
                })
            })
            .collect(),
        following: data
            .follows
            .iter()
            .filter(|f| f.follower_id == id)
            .map(|f| link(&f.followee_id))
            .collect(),
        followers: data
            .follows
            .iter()
            .filter(|f| f.followee_id == id)
            .map(|f| link(&f.follower_id))
            .collect(),
        agent: agent.clone(),
    })
}

fn sample() -> (tempfile::TempDir, std::sync::Arc<Core>, String) {
    let dir = tempfile::tempdir().unwrap();
    let core = Core::open(dir.path(), CoreOptions::default()).unwrap();
    let id = core.load_sample().unwrap().simulation_id;
    (dir, core, id)
}

#[test]
fn a_page_of_posts_is_the_same_as_from_the_whole_run() {
    let (_dir, core, id) = sample();
    let data = core.store.run_data(&id).unwrap();
    let mut requests = vec![PostsRequest::default()];
    let mut add = |change: &dyn Fn(&mut PostsRequest)| {
        for mut request in requests.clone() {
            change(&mut request);
            requests.push(request);
        }
    };
    add(&|request| request.round = Some(1));
    add(&|request| request.kind = Some(PostKind::Reply));
    add(&|request| request.theme_id = Some(data.themes[0].id.clone()));
    add(&|request| request.agent_id = Some(data.posts[0].agent_id.clone()));
    add(&|request| (request.offset, request.limit) = (Some(3), Some(5)));
    requests.push(PostsRequest {
        theme_id: Some("other".to_owned()),
        ..PostsRequest::default()
    });
    requests.push(PostsRequest {
        round: Some(0),
        limit: Some(5000),
        ..PostsRequest::default()
    });
    for mut request in requests {
        request.id.clone_from(&id);
        let page = core.posts(&request).unwrap();
        assert_eq!(page, posts(&data, &request), "{request:?}");
    }
}

#[test]
fn a_person_is_the_same_as_from_the_whole_run() {
    let (_dir, core, id) = sample();
    let data = core.store.run_data(&id).unwrap();
    for one in &data.agents {
        assert_eq!(core.agent(&id, &one.id), agent(&data, &one.id));
    }
    for (id, one) in [
        (id.as_str(), "nobody"),
        ("nothing", data.agents[0].id.as_str()),
    ] {
        assert_eq!(core.agent(id, one).unwrap_err().code, ErrorCode::NotFound);
    }
}

fn graph(core: &Core, id: &str, run: &str, after: usize) -> Graph {
    let request = GraphRequest {
        id: id.to_owned(),
        run: Some(run.to_owned()),
        after: Some(after as u32),
    };
    core.graph_after(&request).unwrap()
}

/// Whoever has some frames gets the rest, and only that.
#[test]
fn newer_frames_are_the_same_as_in_the_whole_graph() {
    let (_dir, core, id) = sample();
    // Also with someone who said nothing in a round, whose view is the one from before.
    let gone = "DELETE FROM agent_states WHERE stage = 'round' AND round = 2 AND agent_id IN
        (SELECT id FROM agents ORDER BY position LIMIT 5)";
    for change in ["", gone] {
        core.store.write(|t| Ok(t.execute_batch(change)?)).unwrap();
        let whole = core.graph(&id).unwrap();
        assert!(whole.frames.len() > 3);
        assert_eq!(
            (whole.after, whole.frame_count as usize),
            (0, whole.frames.len())
        );
        for held in 1..=whole.frames.len() {
            let newer = graph(&core, &id, &whole.run, held);
            assert_eq!(newer.frames, whole.frames[held..], "{held}");
            assert_eq!(newer.after as usize, held);
            assert_eq!(newer.frame_count, whole.frame_count);
            assert_eq!(newer.run, whole.run);
            assert!(newer.agents.is_empty() && newer.follows.is_empty());
        }
        // Frames of an earlier run, or more of them than there are, are worth nothing.
        assert_eq!(graph(&core, &id, "another run", 2), whole);
        assert_eq!(graph(&core, &id, &whole.run, 99), whole);
        assert_eq!(graph(&core, &id, &whole.run, 0), whole);
    }
}

/// A run of 100 people and 20 rounds, in which everyone posts now and then.
fn large(core: &Core) -> String {
    let id = core.load_sample().unwrap().simulation_id;
    core.store
        .write(|t| {
            t.execute_batch(
                "DELETE FROM agents; DELETE FROM themes;
                 CREATE TEMP TABLE n AS WITH RECURSIVE n(i) AS
                    (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i < 99) SELECT i FROM n;
                 INSERT INTO agents SELECT 'a' || i, s.id, i, 'Name ' || i, 40, 'Cook', 'Town', '[]',
                    printf('%.300c', 'b'), 1, 1, NULL FROM n, simulations s;
                 INSERT INTO agent_states (agent_id, stage, round, stance, action, answers, reason)
                    SELECT 'a' || n.i, CASE r.i WHEN 0 THEN 'baseline' ELSE 'round' END, r.i, 0.5, 'idle', '{}',
                        printf('%.300c', 'r') FROM n, n r WHERE r.i <= 20;
                 INSERT INTO posts (id, simulation_id, seq, round, agent_id, kind, content)
                    SELECT 'p' || (r.i * 100 + n.i), s.id, r.i * 100 + n.i, r.i, 'a' || n.i, 'post',
                        printf('%.300c', 'c') FROM n, n r, simulations s WHERE r.i <= 20;
                 INSERT INTO reactions SELECT 'a' || n.i, 'p' || ((r.i - 1) * 100 + (n.i + k.i) % 100), r.i, 'agree'
                    FROM n, n r, n k WHERE r.i BETWEEN 1 AND 20 AND k.i BETWEEN 1 AND 3;",
            )?;
            Ok(())
        })
        .unwrap();
    id
}

/// The interface reads these while people look at them, the frames after every round.
#[test]
fn a_part_costs_far_less_than_the_run() {
    let dir = tempfile::tempdir().unwrap();
    let core = Core::open(dir.path(), CoreOptions::default()).unwrap();
    let id = large(&core);
    let fastest = |work: &dyn Fn()| {
        let time = || {
            let begun = Instant::now();
            work();
            begun.elapsed()
        };
        (0..5).map(|_| time()).min().unwrap()
    };
    let load = fastest(&|| {
        core.store.run_data(&id).unwrap();
    });
    let page = PostsRequest {
        id: id.clone(),
        limit: Some(20),
        ..PostsRequest::default()
    };
    let posts = fastest(&|| {
        assert_eq!(core.posts(&page).unwrap().posts.len(), 20);
    });
    let person = fastest(&|| {
        assert_eq!(core.agent(&id, "a7").unwrap().trajectory.len(), 21);
    });
    for (what, time) in [("a page", posts), ("a person", person)] {
        assert!(time * 5 < load, "{what}: {time:?}, the run: {load:?}");
    }

    let begun = Instant::now();
    let whole = core.graph(&id).unwrap();
    let all = begun.elapsed();
    assert_eq!(whole.frame_count, 21);
    let frame = fastest(&|| {
        assert_eq!(graph(&core, &id, &whole.run, 20).frames.len(), 1);
    });
    assert!(frame * 5 < all, "a frame: {frame:?}, all of them: {all:?}");
    // Everyone's state from the start, the last one known and the new one.
    let data = core.store.newest_frames(&id, 20).unwrap();
    assert_eq!((data.states.len(), data.reactions.len()), (300, 300));
    let size = |graph: &Graph| serde_json::to_string(graph).unwrap().len();
    assert!(size(&graph(&core, &id, &whole.run, 20)) * 15 < size(&whole));
}

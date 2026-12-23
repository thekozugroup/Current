//! Who follows whom.

use crate::{
    model::{Agent, Follow},
    util::Rng,
};

/// Builds the follow network from the seed. People mostly follow their own segment and
/// people who are already noticed, by influence and by followers so far.
pub(crate) fn follow_network(agents: &[Agent], seed: u64) -> Vec<Follow> {
    let mut rng = Rng::new(seed, &[3]);
    let mut followers = vec![0u32; agents.len()];
    let mut order: Vec<usize> = (0..agents.len()).collect();
    rng.shuffle(&mut order);
    let mut links = Vec::new();
    for me in order {
        let wanted = 3 + rng.below(1 + (agents.len() / 10).min(5));
        let mut weights: Vec<f64> = agents
            .iter()
            .enumerate()
            .map(|(other, agent)| {
                if other == me {
                    return 0.0;
                }
                let same = agent.segment_id.is_some() && agent.segment_id == agents[me].segment_id;
                let noticed = 0.2 + agent.influence + 0.1 * f64::from(followers[other]);
                noticed * if same { 2.5 } else { 1.0 }
            })
            .collect();
        for _ in 0..wanted {
            let Some(other) = rng.weighted(&weights) else {
                break;
            };
            weights[other] = 0.0;
            followers[other] += 1;
            links.push(Follow {
                follower_id: agents[me].id.clone(),
                followee_id: agents[other].id.clone(),
            });
        }
    }
    links
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::collections::HashSet;

    pub(crate) fn agent(index: usize, segment: &str) -> Agent {
        Agent {
            id: format!("a{index}"),
            name: format!("Agent {index}"),
            age: 40,
            occupation: "Clerk".into(),
            location: "Town".into(),
            traits: vec![],
            bio: String::new(),
            influence: 0.5,
            activity: 0.5,
            segment_id: (!segment.is_empty()).then(|| segment.to_owned()),
        }
    }

    #[test]
    fn network_is_repeatable_valid_and_clustered() {
        let agents: Vec<Agent> = (0..40)
            .map(|i| agent(i, if i < 20 { "x" } else { "y" }))
            .collect();
        let links = follow_network(&agents, 5);
        assert_eq!(links, follow_network(&agents, 5));
        assert_ne!(links, follow_network(&agents, 6));
        assert_eq!(links.iter().collect::<HashSet<_>>().len(), links.len());
        assert!(links.iter().all(|l| l.follower_id != l.followee_id));
        let segment = |id: &str| {
            agents
                .iter()
                .find(|a| a.id == id)
                .unwrap()
                .segment_id
                .clone()
        };
        let inside = links
            .iter()
            .filter(|l| segment(&l.follower_id) == segment(&l.followee_id))
            .count();
        assert!(
            inside * 3 > links.len() * 2 - links.len() / 3,
            "{inside}/{}",
            links.len()
        );
    }

    #[test]
    fn tiny_groups_do_not_loop() {
        assert!(follow_network(&[agent(0, "")], 1).is_empty());
        assert_eq!(follow_network(&[agent(0, ""), agent(1, "")], 1).len(), 2);
    }
}

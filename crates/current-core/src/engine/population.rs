//! Who takes part. Everything that shapes how varied the population is comes from the
//! seed, not the model. The model only turns each skeleton into a person.

use std::collections::HashSet;

use serde_json::Value;

use crate::{
    model::{Agent, Segment, SimulationConfig},
    util::{Rng, clip, new_id, one_line, round_to},
};

/// People asked for in one call. Larger batches start to repeat themselves.
pub(super) const BATCH: usize = 8;

const AGES: [(u32, u32); 6] = [(18, 24), (25, 34), (35, 44), (45, 54), (55, 64), (65, 82)];
const AFFECTED: [&str; 3] = ["Barely affected", "Somewhat affected", "Directly affected"];
/// Opposites: whoever is open to something new stands against somebody who is not. Most
/// questions are about a change, so a deck that leans one way would answer for the people.
const ATTITUDE: [[&str; 2]; 2] = [
    ["Likes trying new things", "Prefers things as they are"],
    ["Adapts to change easily", "Slow to accept change"],
];
const TALK: [(&str, f64); 3] = [
    ("Quiet", 0.3),
    ("Speaks up now and then", 0.6),
    ("Talkative", 0.9),
];
const STYLE: [&str; 5] = [
    "Writes short, blunt sentences",
    "Writes casually",
    "Writes carefully and politely",
    "Uses dry humour",
    "Tells small stories from daily life",
];
/// Letters that start common first names in many languages.
const INITIALS: [char; 20] = [
    'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'K', 'L', 'M', 'N', 'O', 'P', 'R', 'S', 'T',
    'V',
];

/// What is decided about a person before the model writes them.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Skeleton {
    pub segment: Option<usize>,
    pub ages: (u32, u32),
    pub traits: Vec<String>,
    pub initial: char,
    pub influence: f64,
    pub activity: f64,
}

/// Head count per segment, by largest remainder. One entry of the full size when there
/// are no segments.
pub(super) fn segment_sizes(size: u32, segments: &[Segment]) -> Vec<u32> {
    if segments.is_empty() {
        return vec![size];
    }
    let total: f64 = segments.iter().map(|s| s.share.max(0.0)).sum();
    if total <= 0.0 {
        return vec![0; segments.len()];
    }
    let exact: Vec<f64> = segments
        .iter()
        .map(|s| s.share.max(0.0) / total * f64::from(size))
        .collect();
    let mut sizes: Vec<u32> = exact.iter().map(|e| e.floor() as u32).collect();
    let mut order: Vec<usize> = (0..segments.len()).collect();
    order.sort_by(|a, b| {
        exact[*b]
            .fract()
            .total_cmp(&exact[*a].fract())
            .then(a.cmp(b))
    });
    let missing = size.saturating_sub(sizes.iter().sum()) as usize;
    for index in order.into_iter().cycle().take(missing) {
        sizes[index] += 1;
    }
    sizes
}

/// Values dealt so that every level appears about equally often, in random order.
fn dealt<T: Clone>(levels: &[T], count: usize, rng: &mut Rng) -> Vec<T> {
    let mut deck: Vec<T> = Vec::with_capacity(count + levels.len());
    while deck.len() < count {
        let mut round = levels.to_vec();
        rng.shuffle(&mut round);
        deck.extend(round);
    }
    deck.truncate(count);
    rng.shuffle(&mut deck);
    deck
}

/// Attitudes dealt in opposite pairs, so as many people are open to change as are not. With
/// an odd count, `open` says which side has the one more.
fn attitudes(count: usize, open: bool, rng: &mut Rng) -> Vec<&'static str> {
    let mut deck: Vec<&str> = dealt(&ATTITUDE, count.div_ceil(2), rng)
        .into_iter()
        .flat_map(|[for_it, against]| {
            if open {
                [for_it, against]
            } else {
                [against, for_it]
            }
        })
        .take(count)
        .collect();
    rng.shuffle(&mut deck);
    deck
}

/// Draws every skeleton, segment by segment.
pub(super) fn skeletons(config: &SimulationConfig, seed: u64) -> Vec<Skeleton> {
    let segments = &config.population.segments;
    let mut all = Vec::new();
    let mut initials = Rng::new(seed, &[1, 0]);
    let mut letters = dealt(&INITIALS, config.population.size as usize, &mut initials).into_iter();
    // Segments with an odd size take turns, so that the whole group does not lean either.
    let mut open = initials.unit() < 0.5;
    for (index, size) in segment_sizes(config.population.size, segments)
        .into_iter()
        .enumerate()
    {
        let size = size as usize;
        let mut rng = Rng::new(seed, &[1, 1 + index as u64]);
        let ages = dealt(&AGES, size, &mut rng);
        let affected = dealt(&AFFECTED, size, &mut rng);
        let attitude = attitudes(size, open, &mut rng);
        open ^= size % 2 == 1;
        let talk = dealt(&TALK, size, &mut rng);
        let style = dealt(&STYLE, size, &mut rng);
        for i in 0..size {
            all.push(Skeleton {
                segment: (!segments.is_empty()).then_some(index),
                ages: ages[i],
                traits: [affected[i], attitude[i], talk[i].0, style[i]]
                    .map(str::to_owned)
                    .to_vec(),
                initial: letters.next().unwrap_or('A'),
                // Squared, so a few people are widely noticed and most are not.
                influence: round_to(0.1 + 0.9 * rng.unit().powi(2), 2),
                activity: round_to(talk[i].1 + (rng.unit() - 0.5) * 0.2, 2),
            });
        }
    }
    all
}

/// What the model writes about one person.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Sketch {
    name: String,
    age: u32,
    occupation: String,
    location: String,
    bio: String,
}

/// Reads a batch. Entry `i` answers skeleton `i`, and is `None` when it is missing or
/// has no name.
pub(super) fn read_batch(value: &Value, size: usize) -> Result<Vec<Option<Sketch>>, String> {
    let people = value
        .as_array()
        .or_else(|| value["people"].as_array())
        .or_else(|| value.as_object()?.values().find_map(Value::as_array))
        .ok_or("the key \"people\" with a list is missing")?;
    let mut batch = vec![None; size];
    let numbered = |person: &Value| {
        let n = person["n"]
            .as_u64()
            .or_else(|| person["n"].as_str()?.trim().parse().ok())?;
        usize::try_from(n).ok()?.checked_sub(1)
    };
    // Entries that carry a usable number go first. The rest fill what is left, so no one
    // is overwritten.
    let mut unplaced = Vec::new();
    let mut order: Vec<(usize, &Value)> = Vec::new();
    let mut claimed = HashSet::new();
    for person in people {
        match numbered(person).filter(|slot| *slot < size && claimed.insert(*slot)) {
            Some(slot) => order.push((slot, person)),
            None => unplaced.push(person),
        }
    }
    let free = (0..size).filter(|slot| !claimed.contains(slot));
    order.extend(free.zip(unplaced));
    for (slot, person) in order {
        let field = |key: &str, max| {
            person[key]
                .as_str()
                .map(one_line)
                .filter(|text| !text.is_empty())
                .map(|text| clip(&text, max))
        };
        let (Some(name), Some(place)) = (field("name", 60), batch.get_mut(slot)) else {
            continue;
        };
        let age = person["age"]
            .as_u64()
            .or_else(|| person["age"].as_str()?.trim().parse().ok())
            .and_then(|age| u32::try_from(age).ok())
            .filter(|age| (5..=110).contains(age))
            .unwrap_or(0);
        *place = Some(Sketch {
            name,
            age,
            occupation: field("occupation", 80).unwrap_or_else(|| "Not given".to_owned()),
            location: field("location", 80).unwrap_or_else(|| "Not given".to_owned()),
            bio: field("bio", 500).unwrap_or_default(),
        });
    }
    if batch.iter().all(Option::is_none) {
        return Err("no person in the list has a \"name\"".to_owned());
    }
    Ok(batch)
}

/// Joins skeletons and sketches into agents with unique names.
pub(super) fn assemble(
    people: Vec<(Skeleton, Sketch)>,
    segments: &[Segment],
    seed: u64,
) -> Vec<Agent> {
    let mut rng = Rng::new(seed, &[2]);
    let mut taken = HashSet::new();
    people
        .into_iter()
        .map(|(skeleton, sketch)| Agent {
            id: new_id(),
            name: unique_name(sketch.name, &mut taken),
            age: if sketch.age == 0 {
                let (low, high) = skeleton.ages;
                low + rng.below((high - low + 1) as usize) as u32
            } else {
                sketch.age
            },
            occupation: sketch.occupation,
            location: sketch.location,
            traits: skeleton.traits,
            bio: sketch.bio,
            influence: skeleton.influence,
            activity: skeleton.activity,
            segment_id: skeleton
                .segment
                .and_then(|index| segments.get(index))
                .map(|segment| segment.id.clone()),
        })
        .collect()
}

/// Adds a middle initial, then a number, until the name is free.
fn unique_name(name: String, taken: &mut HashSet<String>) -> String {
    let mut candidate = name.clone();
    let mut tries = 0;
    while !taken.insert(candidate.to_lowercase()) {
        candidate = match (INITIALS.get(tries), name.split_once(' ')) {
            (Some(letter), Some((first, last))) => format!("{first} {letter}. {last}"),
            (Some(letter), None) => format!("{name} {letter}."),
            (None, _) => format!("{name} {}", tries + 1),
        };
        tries += 1;
    }
    candidate
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Population;
    use serde_json::json;

    fn segment(share: f64) -> Segment {
        Segment {
            share,
            ..Segment::default()
        }
    }

    #[test]
    fn sizes_always_add_up() {
        let thirds = [segment(33.0), segment(33.0), segment(33.0)];
        assert_eq!(segment_sizes(25, &thirds), [9, 8, 8]);
        assert_eq!(segment_sizes(10, &[segment(95.0), segment(5.0)]), [10, 0]);
        assert_eq!(segment_sizes(24, &[]), [24]);
        for size in 4..60 {
            let sizes = segment_sizes(size, &[segment(17.0), segment(29.0), segment(54.0)]);
            assert_eq!(sizes.iter().sum::<u32>(), size);
        }
    }

    #[test]
    fn skeletons_repeat_with_the_seed_and_cover_every_level() {
        let config = SimulationConfig {
            population: Population {
                size: 24,
                segments: vec![segment(50.0), segment(50.0)],
            },
            ..SimulationConfig::default()
        };
        let drawn = skeletons(&config, 7);
        assert_eq!(drawn, skeletons(&config, 7));
        assert_ne!(drawn, skeletons(&config, 8));
        for half in [0, 1] {
            let traits: Vec<&String> = drawn
                .iter()
                .filter(|s| s.segment == Some(half))
                .flat_map(|s| &s.traits)
                .collect();
            for level in AFFECTED.iter().chain(ATTITUDE.as_flattened()).chain(&STYLE) {
                assert!(traits.iter().any(|t| t == level), "{level}");
            }
        }
        assert!(drawn.iter().all(|s| (0.0..=1.0).contains(&s.activity)));
    }

    #[test]
    fn as_many_are_open_to_change_as_are_not() {
        let lean = |people: &[&Skeleton]| -> i32 {
            (people.iter())
                .flat_map(|person| &person.traits)
                .map(|word| {
                    let side = |side: usize| ATTITUDE.iter().any(|pair| pair[side] == word);
                    i32::from(side(0)) - i32::from(side(1))
                })
                .sum()
        };
        for seed in 0..20 {
            for (size, shares) in [(24, vec![]), (31, vec![50.0, 50.0]), (50, vec![1.0; 6])] {
                let segments: Vec<Segment> = shares.into_iter().map(segment).collect();
                let count = segments.len();
                let config = SimulationConfig {
                    population: Population { size, segments },
                    ..SimulationConfig::default()
                };
                let drawn = skeletons(&config, seed);
                let all: Vec<&Skeleton> = drawn.iter().collect();
                assert_eq!(lean(&all).unsigned_abs(), size % 2, "{size} {seed}");
                for index in 0..count {
                    let members: Vec<&Skeleton> = (all.iter().copied())
                        .filter(|person| person.segment == Some(index))
                        .collect();
                    let odd = members.len() as u32 % 2;
                    assert_eq!(lean(&members).unsigned_abs(), odd, "{size} {seed} {index}");
                }
            }
        }
    }

    #[test]
    fn batches_tolerate_gaps_and_wrong_numbering() {
        let value = json!({"people": [
            {"n": 2, "name": "Bo Lund", "age": "44", "occupation": "Baker"},
            {"n": 9, "name": " "},
            {"n": 1, "name": "Ann Ek", "age": 400}
        ]});
        let batch = read_batch(&value, 3).unwrap();
        assert_eq!(batch[1].as_ref().unwrap().age, 44);
        assert_eq!(batch[0].as_ref().unwrap().name, "Ann Ek");
        assert_eq!(batch[2], None);
        assert!(read_batch(&json!({"people": []}), 3).is_err());
        assert!(read_batch(&json!({"text": "hi"}), 3).is_err());
    }

    #[test]
    fn an_entry_without_a_number_never_replaces_another() {
        let names = |value: Value| -> Vec<Option<String>> {
            read_batch(&value, 3)
                .unwrap()
                .into_iter()
                .map(|sketch| sketch.map(|sketch| sketch.name))
                .collect()
        };
        let some = |name: &str| Some(name.to_owned());
        assert_eq!(
            names(json!({"people": [
                {"n": 2, "name": "Bo"}, {"name": "Cy"}, {"n": 1, "name": "Ann"}
            ]})),
            [some("Ann"), some("Bo"), some("Cy")]
        );
        assert_eq!(
            names(json!({"people": [
                {"n": 1, "name": "Ann"}, {"n": 1, "name": "Bo"}, {"n": 7, "name": "Cy"}, {"name": "Di"}
            ]})),
            [some("Ann"), some("Bo"), some("Cy")]
        );
    }

    #[test]
    fn duplicate_names_are_made_unique() {
        let mut taken = HashSet::new();
        let names: Vec<String> = (0..30)
            .map(|_| unique_name("Ann Ek".into(), &mut taken))
            .collect();
        assert_eq!(names[0], "Ann Ek");
        assert_eq!(names[1], "Ann A. Ek");
        assert_eq!(names.iter().collect::<HashSet<_>>().len(), 30);
    }
}

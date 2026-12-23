//! Where each agent is drawn in the graph.
//!
//! Every segment gets a disc, the discs are packed into the drawing area, and a small
//! force simulation arranges the people inside each one: followers pull each other
//! close, everyone else keeps a distance. All randomness comes from the seed and the
//! order of the agents, so the same run always looks the same.

use std::collections::HashMap;

use crate::{
    model::{Agent, Follow},
    util::{Rng, round_to},
};

/// Drawing area the distances are meant for, in pixels. The result is scaled to 0..1.
const WIDTH: f64 = 900.0;
const HEIGHT: f64 = 600.0;
/// Space kept free along the edges, so no circle is cut off.
const EDGE: f64 = 20.0;
/// Part of the area the discs cover.
const COVER: f64 = 0.3;
/// Part of a disc its people cover. A perfect hexagonal packing covers 0.9.
const FILL: f64 = 0.6;
/// Largest distance between neighbours. Small groups would drift apart without it.
const WIDEST: f64 = 64.0;
/// Free space between two discs, as a multiple of the distance between neighbours.
const GAP: f64 = 1.2;

type Point = (f64, f64);

fn distance(a: Point, b: Point) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// A unit vector from `b` to `a`. Any fixed direction will do when they coincide.
fn away(a: Point, b: Point) -> Point {
    let length = distance(a, b);
    if length < 1e-9 {
        (1.0, 0.0)
    } else {
        ((a.0 - b.0) / length, (a.1 - b.1) / length)
    }
}

/// A position from 0 to 1 for every agent, in the order of the agents.
pub(crate) fn layout(agents: &[Agent], follows: &[Follow], seed: u64) -> Vec<Point> {
    if agents.is_empty() {
        return Vec::new();
    }
    let mut rng = Rng::new(seed, &[9]);
    // Members per segment, in order of appearance.
    let mut groups: Vec<(Option<&str>, Vec<usize>)> = Vec::new();
    for (index, agent) in agents.iter().enumerate() {
        let segment = agent.segment_id.as_deref();
        match groups.iter_mut().find(|(id, _)| *id == segment) {
            Some((_, members)) => members.push(index),
            None => groups.push((segment, vec![index])),
        }
    }

    let (across, down) = (WIDTH - 2.0 * EDGE, HEIGHT - 2.0 * EDGE);
    let mut spacing = (COVER * across * down * 4.0 * FILL
        / (std::f64::consts::PI * agents.len() as f64))
        .sqrt()
        .min(WIDEST);
    let (centres, radii) = loop {
        let radii: Vec<f64> = groups
            .iter()
            .map(|(_, members)| spacing / 2.0 * (members.len() as f64 / FILL).sqrt())
            .collect();
        if let Some(centres) = pack(&radii, GAP * spacing, (across, down), &mut rng) {
            break (centres, radii);
        }
        // Smaller discs always fit in the end.
        spacing *= 0.95;
    };

    let positions: HashMap<&str, usize> = agents
        .iter()
        .enumerate()
        .map(|(index, agent)| (agent.id.as_str(), index))
        .collect();
    let mut points = vec![(0.5, 0.5); agents.len()];
    for (((_, members), centre), radius) in groups.iter().zip(&centres).zip(&radii) {
        let local: HashMap<usize, usize> = members
            .iter()
            .enumerate()
            .map(|(at, index)| (*index, at))
            .collect();
        let links: Vec<(usize, usize)> = follows
            .iter()
            .filter_map(|link| {
                let end = |id: &str| local.get(positions.get(id)?).copied();
                Some((end(&link.follower_id)?, end(&link.followee_id)?))
            })
            .collect();
        let arranged = arrange(members.len(), &links, *radius, spacing, &mut rng);
        for (index, point) in members.iter().zip(arranged) {
            if let Some(place) = points.get_mut(*index) {
                let x = (centre.0 + point.0 + EDGE) / WIDTH;
                let y = (centre.1 + point.1 + EDGE) / HEIGHT;
                *place = (
                    round_to(x.clamp(0.0, 1.0), 5),
                    round_to(y.clamp(0.0, 1.0), 5),
                );
            }
        }
    }
    points
}

/// Centres for discs that keep a gap to each other and stay inside the area. `None` when
/// no such arrangement was found.
fn pack(radii: &[f64], gap: f64, area: Point, rng: &mut Rng) -> Option<Vec<Point>> {
    let fits = radii
        .iter()
        .all(|radius| 2.0 * radius <= area.0 && 2.0 * radius <= area.1);
    if !fits {
        return None;
    }
    let middle = (area.0 / 2.0, area.1 / 2.0);
    if radii.len() == 1 {
        return Some(vec![middle]);
    }
    let hold = |point: Point, radius: f64| {
        (
            point.0.clamp(radius, area.0 - radius),
            point.1.clamp(radius, area.1 - radius),
        )
    };
    let turn = rng.unit() * std::f64::consts::TAU;
    let mut centres: Vec<Point> = radii
        .iter()
        .enumerate()
        .map(|(index, radius)| {
            let angle = turn + index as f64 / radii.len() as f64 * std::f64::consts::TAU;
            // Not all on one ring, so that many small discs find the middle.
            let reach = 0.6 + 0.4 * rng.unit();
            hold(
                (
                    middle.0 + middle.0 * reach * angle.cos(),
                    middle.1 + middle.1 * reach * angle.sin(),
                ),
                *radius,
            )
        })
        .collect();
    for _ in 0..400 {
        let mut settled = true;
        let mut moved = centres.clone();
        for (i, (centre, radius)) in centres.iter().zip(radii).enumerate() {
            for (j, (other, theirs)) in centres.iter().zip(radii).enumerate() {
                let short = radius + theirs + gap - distance(*centre, *other);
                if i == j || short <= 1e-6 {
                    continue;
                }
                settled = false;
                let mut push = away(*centre, *other);
                if i > j && distance(*centre, *other) < 1e-9 {
                    push = (-push.0, -push.1);
                }
                if let Some(point) = moved.get_mut(i) {
                    point.0 += push.0 * short * 0.55;
                    point.1 += push.1 * short * 0.55;
                }
            }
        }
        if settled {
            return Some(centres);
        }
        centres = moved
            .into_iter()
            .zip(radii)
            // A little noise frees discs that are stuck against an edge.
            .map(|(point, radius)| {
                let shake = 0.02 * gap;
                hold(
                    (
                        point.0 + (rng.unit() - 0.5) * shake,
                        point.1 + (rng.unit() - 0.5) * shake,
                    ),
                    *radius,
                )
            })
            .collect();
    }
    None
}

/// Places people inside a disc around the origin, at least `spacing` apart.
fn arrange(
    count: usize,
    links: &[(usize, usize)],
    radius: f64,
    spacing: f64,
    rng: &mut Rng,
) -> Vec<Point> {
    let mut points: Vec<Point> = (0..count)
        .map(|_| {
            let reach = radius * rng.unit().sqrt();
            let angle = rng.unit() * std::f64::consts::TAU;
            (reach * angle.cos(), reach * angle.sin())
        })
        .collect();
    const STEPS: usize = 90;
    for step in 0..STEPS {
        let cooling = 1.0 - step as f64 / STEPS as f64;
        let mut forces = vec![(0.0, 0.0); count];
        for (i, (point, force)) in points.iter().zip(&mut forces).enumerate() {
            for (j, other) in points.iter().enumerate() {
                if i == j {
                    continue;
                }
                let push = spacing * spacing / distance(*point, *other).max(spacing * 0.1);
                let direction = away(*point, *other);
                force.0 += direction.0 * push;
                force.1 += direction.1 * push;
            }
        }
        for (a, b) in links {
            let (Some(from), Some(to)) = (points.get(*a), points.get(*b)) else {
                continue;
            };
            let pull = distance(*from, *to) * 0.9;
            let direction = away(*from, *to);
            for (end, sign) in [(*a, -1.0), (*b, 1.0)] {
                if let Some(force) = forces.get_mut(end) {
                    force.0 += sign * direction.0 * pull;
                    force.1 += sign * direction.1 * pull;
                }
            }
        }
        for (point, force) in points.iter_mut().zip(forces) {
            let size = force.0.hypot(force.1).max(1e-9);
            let step = size.min(spacing * cooling);
            point.0 += force.0 / size * step;
            point.1 += force.1 / size * step;
            hold_inside(point, radius);
        }
    }
    on_lattice(&points, spacing)
}

fn hold_inside(point: &mut Point, radius: f64) {
    let reach = point.0.hypot(point.1);
    if reach > radius {
        point.0 *= radius / reach;
        point.1 *= radius / reach;
    }
}

/// Moves every point to a place of its own on a hexagonal grid, near where it was. The
/// only way to promise a distance: pushing overlapping points apart may never settle.
fn on_lattice(points: &[Point], spacing: f64) -> Vec<Point> {
    let rows = (points.len() as f64).sqrt() as i64 + 2;
    let mut places: Vec<Point> = (-rows..=rows)
        .flat_map(|row| {
            (-rows..=rows).map(move |column| {
                let shift = if row % 2 == 0 { 0.0 } else { 0.5 };
                (
                    (column as f64 + shift) * spacing,
                    row as f64 * spacing * 0.75f64.sqrt(),
                )
            })
        })
        .collect();
    // The places nearest the middle, exactly as many as there are points.
    places.sort_by(|a, b| a.0.hypot(a.1).total_cmp(&b.0.hypot(b.1)));
    places.truncate(points.len());
    // The off-centre rest of a small group would lean to one side.
    let share = 1.0 / places.len().max(1) as f64;
    let middle = places.iter().fold((0.0, 0.0), |sum, place| {
        (sum.0 + place.0 * share, sum.1 + place.1 * share)
    });
    for place in &mut places {
        place.0 -= middle.0;
        place.1 -= middle.1;
    }
    // Points far out choose first, or they would be left with places on the other side.
    let mut order: Vec<(usize, Point)> = points.iter().copied().enumerate().collect();
    order.sort_by(|a, b| {
        let reach = |point: &Point| point.0.hypot(point.1);
        reach(&b.1).total_cmp(&reach(&a.1)).then(a.0.cmp(&b.0))
    });
    let mut placed = vec![(0.0, 0.0); points.len()];
    for (index, point) in order {
        let nearest = places
            .iter()
            .enumerate()
            .min_by(|a, b| distance(*a.1, point).total_cmp(&distance(*b.1, point)))
            .map(|(at, _)| at);
        if let (Some(at), Some(place)) = (nearest, placed.get_mut(index)) {
            *place = places.swap_remove(at);
        }
    }
    improve(&mut placed, points);
    // Back towards the free arrangement, as far as the distances allow, so that small
    // groups do not look like a grid.
    let least = (0.6 * spacing).max(22.0).min(0.92 * spacing);
    (0..10)
        .map(|tenth| {
            let grid = f64::from(tenth) / 10.0;
            placed
                .iter()
                .zip(points)
                .map(|(place, point)| {
                    (
                        point.0 + (place.0 - point.0) * grid,
                        point.1 + (place.1 - point.1) * grid,
                    )
                })
                .collect::<Vec<Point>>()
        })
        .find(|mixed| apart(mixed, least))
        .unwrap_or(placed)
}

fn apart(points: &[Point], least: f64) -> bool {
    points.iter().enumerate().all(|(index, a)| {
        points
            .iter()
            .skip(index + 1)
            .all(|b| distance(*a, *b) >= least)
    })
}

/// Swaps pairs of places while that brings points closer to where they want to be.
fn improve(placed: &mut [Point], wanted: &[Point]) {
    let squared = |a: Point, b: Point| (a.0 - b.0).powi(2) + (a.1 - b.1).powi(2);
    for _ in 0..4 {
        let mut changed = false;
        for i in 0..placed.len() {
            for j in i + 1..placed.len() {
                let (Some(&a), Some(&b)) = (placed.get(i), placed.get(j)) else {
                    continue;
                };
                let (Some(&to_a), Some(&to_b)) = (wanted.get(i), wanted.get(j)) else {
                    continue;
                };
                if squared(a, to_b) + squared(b, to_a) + 1e-9 < squared(a, to_a) + squared(b, to_b)
                {
                    placed.swap(i, j);
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::follow_network;

    /// Least distance that keeps 200 circles of 20 pixels apart in 900 x 600.
    const LEGIBLE: f64 = 21.0;

    fn people(sizes: &[usize]) -> Vec<Agent> {
        let mut agents = Vec::new();
        for (segment, size) in sizes.iter().enumerate() {
            for _ in 0..*size {
                agents.push(Agent {
                    id: format!("a{}", agents.len()),
                    name: String::new(),
                    age: 40,
                    occupation: String::new(),
                    location: String::new(),
                    traits: vec![],
                    bio: String::new(),
                    influence: (agents.len() % 10) as f64 / 10.0,
                    activity: 0.5,
                    segment_id: (sizes.len() > 1).then(|| format!("s{segment}")),
                });
            }
        }
        agents
    }

    fn pixels(points: &[Point]) -> Vec<Point> {
        points.iter().map(|p| (p.0 * WIDTH, p.1 * HEIGHT)).collect()
    }

    fn check(agents: &[Agent], follows: &[Follow], seed: u64) -> Vec<Point> {
        let points = layout(agents, follows, seed);
        assert_eq!(points, layout(agents, follows, seed), "deterministic");
        assert_eq!(points.len(), agents.len());
        for (x, y) in &points {
            assert!(
                (0.0..=1.0).contains(x) && (0.0..=1.0).contains(y),
                "{x} {y}"
            );
        }
        let pixels = pixels(&points);
        for (i, a) in pixels.iter().enumerate() {
            for b in &pixels[i + 1..] {
                assert!(
                    distance(*a, *b) >= LEGIBLE,
                    "{} at {a:?} {b:?}",
                    agents.len()
                );
            }
        }
        points
    }

    const SHAPES: [&[usize]; 16] = [
        &[1],
        &[2],
        &[4],
        &[24],
        &[200],
        &[100, 100],
        &[199, 1],
        &[1, 1, 1, 1],
        &[60, 60, 40, 40],
        &[150, 10, 10, 10, 10, 10],
        &[8, 8, 6, 6],
        &[90, 90, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2],
        &[17, 17, 17, 17, 17, 17, 17, 17, 16, 16, 16, 16],
        &[1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
        &[189, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
        &[40, 30, 30, 20, 20, 20, 10, 10, 10, 5, 3, 2],
    ];

    #[test]
    fn every_population_is_legible_and_inside() {
        for sizes in SHAPES {
            let agents = people(sizes);
            for seed in [0, 1, 7, u64::from(u32::MAX)] {
                check(&agents, &follow_network(&agents, seed), seed);
                check(&agents, &[], seed);
            }
        }
        assert!(layout(&[], &[], 1).is_empty());
        let agents = people(&[12, 12]);
        assert_ne!(layout(&agents, &[], 1), layout(&agents, &[], 2));
    }

    fn mean(values: &[f64]) -> f64 {
        values.iter().sum::<f64>() / values.len() as f64
    }

    #[test]
    fn segments_are_separate_and_followers_close() {
        for sizes in [
            &[60usize, 60, 40, 40][..],
            &[8, 8, 6, 6],
            &[100, 100],
            &[17; 11],
        ] {
            let agents = people(sizes);
            for seed in 1..6 {
                let follows = follow_network(&agents, seed);
                let points = pixels(&check(&agents, &follows, seed));
                let linked = |i: usize, j: usize| {
                    let (a, b) = (&agents[i].id, &agents[j].id);
                    follows.iter().any(|f| {
                        (&f.follower_id, &f.followee_id) == (a, b)
                            || (&f.follower_id, &f.followee_id) == (b, a)
                    })
                };
                let (mut friends, mut others, mut between) = (vec![], vec![], vec![]);
                let (mut nearest_inside, mut nearest_outside) = (vec![], f64::MAX);
                for i in 0..agents.len() {
                    let mut nearest = f64::MAX;
                    for j in 0..agents.len() {
                        if i == j {
                            continue;
                        }
                        let apart = distance(points[i], points[j]);
                        if agents[i].segment_id != agents[j].segment_id {
                            between.push(apart);
                            nearest_outside = nearest_outside.min(apart);
                        } else {
                            nearest = nearest.min(apart);
                            let list = if linked(i, j) {
                                &mut friends
                            } else {
                                &mut others
                            };
                            list.push(apart);
                        }
                    }
                    nearest_inside.push(nearest);
                }
                let within = mean(&[friends.clone(), others.clone()].concat());
                assert!(within * 1.6 < mean(&between), "{within} {}", mean(&between));
                // The gap between groups is wider than the one between neighbours.
                assert!(nearest_outside > 1.5 * mean(&nearest_inside), "{sizes:?}");
                assert!(
                    mean(&friends) < 0.97 * mean(&others),
                    "{sizes:?} {seed}: {} {}",
                    mean(&friends),
                    mean(&others)
                );
            }
        }
    }

    #[test]
    fn strange_input_gives_ordinary_numbers() {
        let mut agents = people(&[3, 3]);
        agents[0].influence = f64::NAN;
        // Links to no one, to oneself and twice the same.
        let link = |a: &str, b: &str| Follow {
            follower_id: a.into(),
            followee_id: b.into(),
        };
        let follows = [
            link("a0", "gone"),
            link("a0", "a0"),
            link("a1", "a2"),
            link("a1", "a2"),
        ];
        for (x, y) in check(&agents, &follows, 3) {
            assert!(x.is_finite() && y.is_finite());
        }
    }

    #[test]
    fn two_hundred_agents_take_little_time() {
        let agents = people(&[60, 60, 40, 40]);
        let follows = follow_network(&agents, 1);
        let started = std::time::Instant::now();
        let runs = 5;
        for seed in 0..runs {
            layout(&agents, &follows, seed);
        }
        let each = started.elapsed() / runs as u32;
        // stderr, so that `--nocapture` shows it.
        eprintln!("layout of 200 agents: {each:?}");
        // The promise is for release builds. Debug builds are many times slower.
        if !cfg!(debug_assertions) {
            assert!(each.as_millis() < 50, "{each:?}");
        }
    }
}

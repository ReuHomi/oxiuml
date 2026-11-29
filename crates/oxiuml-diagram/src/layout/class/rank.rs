use std::collections::{BTreeMap, VecDeque};

use oxiuml_syntax::{Direction, NodeName, Relation, RelationEnd};

use crate::geom::{Doc, Point, Size};

use super::super::common::{count, narrow};

pub(super) const ORIGIN: i32 = 20;
pub(super) const IN_LAYER: i32 = 60;
pub(super) const BETWEEN_LAYERS: i32 = 80;

type Edge = (usize, usize);

pub(super) fn positions(
    names: &[&NodeName],
    slots: &[Size<Doc>],
    relations: &[Relation],
    direction: Direction,
) -> Vec<Point<Doc>> {
    let indices: BTreeMap<_, _> = names
        .iter()
        .enumerate()
        .map(|(i, &name)| (name, i))
        .collect();
    let mut edges: Vec<_> = relations
        .iter()
        .filter_map(|r| oriented_edge(r, &indices))
        .collect();
    reverse_back_edges(names.len(), &mut edges);
    let (mut up, mut down) = (vec![Vec::new(); names.len()], vec![Vec::new(); names.len()]);
    for (a, b) in edges {
        down[a].push(b);
        up[b].push(a);
    }
    let mut layers = layers(&up, &down);
    order_layers(&mut layers, &up, &down);
    coordinates(&layers, slots, direction)
}

fn oriented_edge(r: &Relation, indices: &BTreeMap<&NodeName, usize>) -> Option<Edge> {
    if r.from == r.to || r.from_end == RelationEnd::Lollipop || r.to_end == RelationEnd::Lollipop {
        return None;
    }
    let (&from, &to) = (indices.get(&r.from)?, indices.get(&r.to)?);
    let parent = |end| {
        matches!(
            end,
            RelationEnd::Extension | RelationEnd::Composition | RelationEnd::Aggregation
        )
    };
    let from_above = parent(r.from_end)
        || !parent(r.to_end)
            && (r.from_end != RelationEnd::Dependency || r.to_end == RelationEnd::Dependency);
    Some(if from_above { (from, to) } else { (to, from) })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Visit {
    New,
    Active,
    Done,
}

fn reverse_back_edges(n: usize, edges: &mut [Edge]) {
    let mut out = vec![Vec::new(); n];
    for (i, &(from, _)) in edges.iter().enumerate() {
        out[from].push(i);
    }
    let mut state = vec![Visit::New; n];
    let mut stack = Vec::new();
    for start in 0..n {
        if state[start] != Visit::New {
            continue;
        }
        state[start] = Visit::Active;
        stack.push((start, out[start].iter()));
        while let Some((node, children)) = stack.last_mut() {
            if let Some(&edge) = children.next() {
                let (from, to) = edges[edge];
                match state[to] {
                    Visit::New => {
                        state[to] = Visit::Active;
                        stack.push((to, out[to].iter()));
                    }
                    Visit::Active => edges[edge] = (to, from),
                    Visit::Done => {}
                }
            } else {
                state[*node] = Visit::Done;
                stack.pop();
            }
        }
    }
}

fn layers(up: &[Vec<usize>], down: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let mut parents: Vec<_> = up.iter().map(Vec::len).collect();
    let mut ready: VecDeque<_> = (0..up.len()).filter(|&i| parents[i] == 0).collect();
    let mut rank = vec![0usize; up.len()];
    while let Some(node) = ready.pop_front() {
        for &child in &down[node] {
            rank[child] = rank[child].max(rank[node].saturating_add(1));
            parents[child] -= 1;
            if parents[child] == 0 {
                ready.push_back(child);
            }
        }
    }
    let mut layers = vec![Vec::new(); rank.iter().copied().max().unwrap_or(0) + 1];
    let mut isolated = Vec::new();
    for (i, k) in rank.into_iter().enumerate() {
        if up[i].is_empty() && down[i].is_empty() {
            isolated.push(i);
        } else {
            layers[k].push(i);
        }
    }
    layers[0].extend(isolated);
    layers
}

fn order_layers(layers: &mut [Vec<usize>], up: &[Vec<usize>], down: &[Vec<usize>]) {
    for sweep in 0..4 {
        let downward = sweep % 2 == 0;
        for k in 1..layers.len() {
            let (current, adjacent, links) = if downward {
                (k, k - 1, up)
            } else {
                (layers.len() - 1 - k, layers.len() - k, down)
            };
            let pos: BTreeMap<_, _> = layers[adjacent]
                .iter()
                .enumerate()
                .map(|(i, &node)| (node, i))
                .collect();
            let bary: BTreeMap<_, _> = layers[current]
                .iter()
                .enumerate()
                .map(|(i, &node)| {
                    let (sum, total) = links[node]
                        .iter()
                        .filter_map(|n| pos.get(n))
                        .fold((0.0, 0.0), |(sum, n), &p| (sum + count(p), n + 1.0));
                    (node, if total == 0.0 { count(i) } else { sum / total })
                })
                .collect();
            layers[current].sort_by(|a, b| bary[a].total_cmp(&bary[b]).then(a.cmp(b)));
        }
    }
}

fn coordinates(
    layers: &[Vec<usize>],
    slots: &[Size<Doc>],
    direction: Direction,
) -> Vec<Point<Doc>> {
    let horizontal = matches!(direction, Direction::Lr | Direction::Rl);
    let flipped = matches!(direction, Direction::Bt | Direction::Rl);
    let dimensions = |n: usize| {
        let Size { width, height } = slots[n];
        if horizontal {
            (i64::from(width), i64::from(height))
        } else {
            (i64::from(height), i64::from(width))
        }
    };
    let spans: Vec<_> = layers
        .iter()
        .map(|layer| {
            layer
                .iter()
                .enumerate()
                .fold((0i64, 0i64), |(main, cross), (i, &n)| {
                    let (m, c) = dimensions(n);
                    (
                        main.max(m),
                        cross.saturating_add(c).saturating_add(if i == 0 {
                            0
                        } else {
                            i64::from(IN_LAYER)
                        }),
                    )
                })
        })
        .collect();
    let max_cross = spans.iter().map(|&(_, cross)| cross).max().unwrap_or(0);
    let total_main = spans.iter().enumerate().fold(0i64, |sum, (i, &(main, _))| {
        sum.saturating_add(main)
            .saturating_add(if i == 0 { 0 } else { i64::from(BETWEEN_LAYERS) })
    });
    let mut points = vec![Point::default(); slots.len()];
    let mut main = 0i64;
    for (layer, &(main_span, cross_span)) in layers.iter().zip(&spans) {
        let mut cross = (max_cross - cross_span) / 20 * 10;
        for &n in layer {
            let (m, c) = dimensions(n);
            let value = if flipped {
                total_main.saturating_sub(main).saturating_sub(m)
            } else {
                main
            };
            let abs_main = narrow(i64::from(ORIGIN).saturating_add(value));
            let abs_cross = narrow(i64::from(ORIGIN).saturating_add(cross));
            points[n] = if horizontal {
                Point::new(abs_main, abs_cross)
            } else {
                Point::new(abs_cross, abs_main)
            };
            cross = cross.saturating_add(c).saturating_add(i64::from(IN_LAYER));
        }
        main = main
            .saturating_add(main_span)
            .saturating_add(i64::from(BETWEEN_LAYERS));
    }
    points
}

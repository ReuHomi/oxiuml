use std::collections::BTreeMap;

use oxiuml_sync::Directives;
use oxiuml_syntax::{ClassDiagram, Direction, NodeName, Relation, RelationEnd};

use crate::{
    ElementKey, Layout,
    geom::{Doc, Grid, Point, Rect, Size},
};

use super::{
    super::common::{MAX_SIDE, bottom, right},
    rank::{BETWEEN_LAYERS, ORIGIN, positions},
};

const NEW_GAP: i32 = 60;
const CLEARANCE: i64 = 20;

pub(super) fn boxes<'a>(
    model: &ClassDiagram,
    names: &[&'a NodeName],
    sizes: &[Size<Doc>],
    extra: &[i32],
    directives: &Directives,
    previous: Option<&Layout>,
) -> BTreeMap<&'a NodeName, Rect<Doc>> {
    let slots: Vec<_> = sizes
        .iter()
        .zip(extra)
        .map(|(s, &e)| Size::new(s.width.saturating_add(e), s.height))
        .collect();
    let dir = model.direction.unwrap_or(Direction::Tb);
    let automatic = previous
        .is_none()
        .then(|| positions(names, &slots, &model.relations, dir));
    let mut placed = BTreeMap::new();
    let mut occupied = Vec::new();
    let mut waiting = Vec::new();
    for (i, &name) in names.iter().enumerate() {
        let old = previous.and_then(|p| p.get(&ElementKey::Class(name.clone())));
        let fixed = directives.layout.get(name).copied();
        let was_fixed = previous.and_then(|p| p.fixed.get(name).copied());
        let origin = if fixed.is_some() && fixed != was_fixed {
            fixed.map(Point::from)
        } else {
            old.map(|e| e.bounds.origin)
                .or_else(|| fixed.map(Point::from))
        };
        if let Some(origin) = origin.or_else(|| automatic.as_ref().map(|p| p[i])) {
            let mut size = sizes[i];
            if !directives.size.contains_key(name) {
                size.width = size.width.max(old.map_or(0, |e| e.bounds.size.width));
            }
            placed.insert(name, Rect { origin, size });
            occupied.push(Rect {
                origin,
                size: Size::new(
                    size.width.min(MAX_SIDE).saturating_add(extra[i]),
                    size.height,
                ),
            });
        } else {
            waiting.push(i);
        }
    }
    let rightmost = occupied.iter().copied().map(right).fold(0, i32::max);
    let column = Grid::DOCUMENT.ceil(ORIGIN.max(rightmost.saturating_add(NEW_GAP)));
    while !waiting.is_empty() {
        let (which, anchor) = waiting
            .iter()
            .enumerate()
            .find_map(|(k, &i)| {
                related_box(names[i], &model.relations, &placed).map(|b| (k, Some(b)))
            })
            .unwrap_or((0, None));
        let i = waiting.remove(which);
        let slot = anchor.map_or_else(
            || first_free(Point::new(column, ORIGIN), slots[i], false, &occupied),
            |anchor| beside_related(anchor, slots[i], dir, &occupied),
        );
        occupied.push(slot);
        placed.insert(
            names[i],
            Rect {
                origin: slot.origin,
                size: sizes[i],
            },
        );
    }
    placed
}

fn related_box(
    name: &NodeName,
    relations: &[Relation],
    boxes: &BTreeMap<&NodeName, Rect<Doc>>,
) -> Option<Rect<Doc>> {
    relations.iter().find_map(|r| {
        if r.from_end == RelationEnd::Lollipop
            || r.to_end == RelationEnd::Lollipop
            || r.from == r.to
        {
            return None;
        }
        if &r.from == name {
            boxes.get(&r.to).copied()
        } else if &r.to == name {
            boxes.get(&r.from).copied()
        } else {
            None
        }
    })
}

fn beside_related(
    anchor: Rect<Doc>,
    size: Size<Doc>,
    dir: Direction,
    occupied: &[Rect<Doc>],
) -> Rect<Doc> {
    let Point { x, y } = anchor.origin;
    let gap = BETWEEN_LAYERS;
    let (start, slide_right) = match dir {
        Direction::Tb => (Point::new(x, bottom(anchor).saturating_add(gap)), true),
        Direction::Bt => (
            Point::new(x, y.saturating_sub(gap).saturating_sub(size.height)),
            true,
        ),
        Direction::Lr => (Point::new(right(anchor).saturating_add(gap), y), false),
        Direction::Rl => (
            Point::new(x.saturating_sub(gap).saturating_sub(size.width), y),
            false,
        ),
    };
    first_free(start, size, slide_right, occupied)
}

fn first_free(
    origin: Point<Doc>,
    size: Size<Doc>,
    slide_right: bool,
    occupied: &[Rect<Doc>],
) -> Rect<Doc> {
    let mut rect = Rect { origin, size };
    for _ in 0..=occupied.len() {
        let Some(hit) = occupied.iter().find(|&&old| too_close(rect, old)).copied() else {
            break;
        };
        if slide_right {
            rect.origin.x = right(hit).saturating_add(NEW_GAP);
        } else {
            rect.origin.y = bottom(hit).saturating_add(NEW_GAP);
        }
    }
    rect
}

fn too_close(a: Rect<Doc>, b: Rect<Doc>) -> bool {
    fn within(a: i32, b: i32, span: i32) -> bool {
        i64::from(a) < i64::from(b) + i64::from(span) + CLEARANCE
    }
    within(a.origin.x, b.origin.x, b.size.width)
        && within(b.origin.x, a.origin.x, a.size.width)
        && within(a.origin.y, b.origin.y, b.size.height)
        && within(b.origin.y, a.origin.y, a.size.height)
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxiuml_syntax::{Diagram, parse};

    #[test]
    fn first_free_skips_each_obstacle() {
        // ClassDiagramConverterTest.firstFreeSlidesPastEveryObstacleInOneDirection
        let occupied = [Rect::new(100, 220, 80, 40), Rect::new(230, 200, 50, 50)];
        let start = Point::new(100, 220);
        let size = Size::new(60, 30);
        let right = first_free(start, size, true, &occupied);
        let down = first_free(start, size, false, &occupied);
        assert_eq!(right.origin, Point::new(340, 220));
        assert_eq!(down.origin, Point::new(100, 320));
        assert!(
            occupied
                .iter()
                .all(|&old| !too_close(old, right) && !too_close(old, down))
        );
    }

    #[test]
    fn find_first_drawable_relative() {
        // ClassDiagramConverterTest.relatedBoxSkipsLollipopSelfAndUnplacedRelations
        let Diagram::Class(model) = parse("classDiagram\nN -- N\nI ()-- N\nN -- B\nA <|-- N")
            .diagram
            .unwrap()
        else {
            unreachable!()
        };
        let old_name = NodeName::from("A");
        let name = NodeName::from("N");
        let old = Rect::new(0, 0, 10, 10);
        let placed = BTreeMap::from([(&old_name, old)]);
        assert_eq!(related_box(&name, &model.relations, &placed), Some(old));
        assert_eq!(related_box(&name, &model.relations[..3], &placed), None);
    }
}

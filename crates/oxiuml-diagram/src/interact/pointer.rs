use super::{
    Commit, Cursor, Effect, Gesture, HitPart, PointerButton, PointerEvent, PointerKind,
    ResizeDirection, Scene, Selection,
    hit::{hit_test, screen_bounds, straightened},
    sticking::{self, Attachment},
};
use crate::{
    ElementKey,
    geom::{Doc, Grid, Point, Rect, RelPoint, Screen, Vector, View},
};

/// State retained between a press and the first active drag sample.
#[derive(Clone, Debug, PartialEq)]
pub struct Press {
    start: Point<Screen>,
    mode: PressMode,
}

#[derive(Clone, Debug, PartialEq)]
enum PressMode {
    Element(ElementKey, HitPart),
    Toggle(Option<ElementKey>),
    EmptyLasso,
    Pan,
    Ignore,
}

/// Snapshot for a move of a selected set of elements.
#[derive(Clone, Debug, PartialEq)]
pub struct Drag {
    keys: Vec<ElementKey>,
    attachments: Vec<Attachment>,
    primary: ElementKey,
    last: Point<Doc>,
    changed: bool,
}

/// Snapshot for dragging a box edge or corner.
#[derive(Clone, Debug, PartialEq)]
pub struct ResizeDrag {
    key: ElementKey,
    direction: ResizeDirection,
    attachments: Vec<Attachment>,
    last: Point<Doc>,
    changed: bool,
}

/// Snapshot for dragging a path point; its index does not follow hover hits.
#[derive(Clone, Debug, PartialEq)]
pub struct PointDrag {
    key: ElementKey,
    index: usize,
    insert: Option<RelPoint>,
    last: Point<Doc>,
    changed: bool,
}

pub(super) fn handle(
    gesture: Gesture,
    event: PointerEvent,
    scene: &Scene<'_>,
    view: View,
) -> (Gesture, Vec<Effect>) {
    use PointerKind::{Down, Move, Up};
    match (gesture, event.kind) {
        (Gesture::Idle, Down) => down(event, scene, view),
        (Gesture::Idle, Move) => (
            Gesture::Idle,
            vec![Effect::SetCursor(cursor(scene, view, event.pos))],
        ),
        (active, Move) => movement(active, event, scene, view),
        (active, Up) => release(active, event, scene, view),
        (active, Down) => (active, Vec::new()),
    }
}

fn down(event: PointerEvent, scene: &Scene<'_>, view: View) -> (Gesture, Vec<Effect>) {
    if event.button == PointerButton::Middle {
        return (
            Gesture::Pan {
                last: cell(view.grid, event.pos),
                button: event.button,
            },
            vec![Effect::SetCursor(Cursor::Move)],
        );
    }
    let hit = hit_test(scene, &view, event.pos);
    let key = hit.map(|hit| hit.element.key.clone());
    let selected = key
        .as_ref()
        .is_some_and(|key| scene.selection.keys.contains(key));
    if event.button == PointerButton::Right {
        return (
            Gesture::Idle,
            if key.is_some() {
                vec![Effect::Select(select(scene, key, selected))]
            } else {
                Vec::new()
            },
        );
    }
    let mut effects = Vec::new();
    let mode = if event.modifiers.command {
        if key.is_some() {
            effects.push(Effect::Select(select(scene, key.clone(), true)));
            PressMode::Toggle(key.filter(|_| selected))
        } else if scene.selection.keys.is_empty() {
            PressMode::EmptyLasso
        } else {
            PressMode::Ignore
        }
    } else {
        effects.push(Effect::Select(select(scene, key.clone(), selected)));
        match (key, hit) {
            (Some(key), Some(hit)) => PressMode::Element(key, hit.part),
            _ => PressMode::Pan,
        }
    };
    (
        Gesture::Pressed {
            press: Press {
                start: event.pos,
                mode,
            },
        },
        effects,
    )
}

fn begin_drag(
    press: Press,
    pos: Point<Screen>,
    scene: &Scene<'_>,
    view: View,
) -> (Gesture, Vec<Effect>) {
    let last = cell(view.grid, pos);
    let active = match &press.mode {
        PressMode::Ignore => Gesture::Pressed { press },
        PressMode::Toggle(_) if in_tolerance(press.start, pos) => {
            return (Gesture::Pressed { press }, Vec::new());
        }
        PressMode::Toggle(_) | PressMode::EmptyLasso => {
            return (
                Gesture::Lasso { start: press.start },
                vec![
                    Effect::Select(Selection::default()),
                    Effect::SetCursor(Cursor::Default),
                    Effect::SetLasso(Some(frame(press.start, pos))),
                ],
            );
        }
        PressMode::Pan => {
            return pan(
                cell(view.grid, press.start),
                PointerButton::Left,
                pos,
                view.grid,
            );
        }
        PressMode::Element(key, part) => match part {
            HitPart::Resize(direction) => Gesture::Resize {
                drag: ResizeDrag {
                    key: key.clone(),
                    direction: *direction,
                    attachments: sticking::capture(
                        scene,
                        std::slice::from_ref(key),
                        &scene.selection.keys,
                    ),
                    last,
                    changed: false,
                },
            },
            HitPart::RelationPoint(index) => Gesture::DragRelationPoint {
                drag: PointDrag {
                    key: key.clone(),
                    index: *index,
                    insert: None,
                    last,
                    changed: false,
                },
            },
            HitPart::RelationSegment(index) => {
                let insert = scene
                    .get(key)
                    .map(|e| snap_bend(press.start, e.bounds.origin, view));
                Gesture::DragRelationPoint {
                    drag: PointDrag {
                        key: key.clone(),
                        index: index + 1,
                        insert,
                        last,
                        changed: false,
                    },
                }
            }
            HitPart::Body | HitPart::RelationCenter => Gesture::DragElements {
                drag: Drag {
                    keys: scene.selection.keys.clone(),
                    primary: key.clone(),
                    attachments: sticking::capture(
                        scene,
                        &scene.selection.keys,
                        &scene.selection.keys,
                    ),
                    last,
                    changed: false,
                },
            },
        },
    };
    (active, Vec::new())
}

fn movement(
    active: Gesture,
    event: PointerEvent,
    scene: &Scene<'_>,
    view: View,
) -> (Gesture, Vec<Effect>) {
    let mut effects = Vec::new();
    let pos = event.pos;
    let grid = view.grid;
    let shift = event.modifiers.shift;
    let next = match active {
        Gesture::Pressed { press } => return begin_drag(press, pos, scene, view),
        Gesture::Pan { last, button } => return pan(last, button, pos, grid),
        Gesture::DragElements { mut drag } => {
            if let Some(delta) = sample(&mut drag.last, pos, grid) {
                drag.changed = true;
                effects =
                    sticking::translate(scene, &drag.keys, &drag.attachments, delta, shift, grid);
            }
            Gesture::DragElements { drag }
        }
        Gesture::Resize { mut drag } => {
            if let Some((delta, element)) =
                sample(&mut drag.last, pos, grid).zip(scene.get(&drag.key))
            {
                let bounds = resize(element.bounds, drag.direction, delta, shift);
                if bounds != element.bounds {
                    drag.changed = true;
                    effects.push(Effect::Resize {
                        key: drag.key.clone(),
                        bounds,
                    });
                    if !shift {
                        effects.extend(sticking::follow(
                            scene,
                            &drag.attachments,
                            [(&drag.key, element.bounds, bounds)],
                            grid,
                        ));
                    }
                }
            }
            Gesture::Resize { drag }
        }
        Gesture::DragRelationPoint { mut drag } => {
            if let Some(delta) = sample(&mut drag.last, pos, grid) {
                drag.changed = true;
                if let Some(at) = drag.insert.take() {
                    effects.push(Effect::InsertRelationPoint {
                        key: drag.key.clone(),
                        index: drag.index,
                        at,
                    });
                }
                effects.push(Effect::MoveRelationPoint {
                    key: drag.key.clone(),
                    index: drag.index,
                    delta,
                });
            }
            Gesture::DragRelationPoint { drag }
        }
        Gesture::Lasso { start } => {
            effects.push(Effect::SetLasso(Some(frame(start, pos))));
            Gesture::Lasso { start }
        }
        Gesture::Idle => Gesture::Idle,
    };
    (next, effects)
}

fn release(
    active: Gesture,
    event: PointerEvent,
    scene: &Scene<'_>,
    view: View,
) -> (Gesture, Vec<Effect>) {
    let initiating = match active {
        Gesture::Pan { button, .. } => button,
        _ => PointerButton::Left,
    };
    if initiating != event.button {
        return (active, Vec::new());
    }
    let mut effects = Vec::new();
    match active {
        Gesture::Pressed {
            press:
                Press {
                    mode: PressMode::Toggle(Some(key)),
                    ..
                },
        } => effects.push(Effect::Select(deselect(scene, &key))),
        Gesture::DragElements { drag } if drag.changed => {
            cleanup(scene, &drag.primary, &mut effects);
            let direct_routes = drag
                .keys
                .into_iter()
                .filter(|key| {
                    scene
                        .get(key)
                        .is_some_and(|element| element.kind == crate::ElementKind::Relation)
                })
                .collect();
            effects.push(Effect::Commit {
                edit: Commit { direct_routes },
            });
        }
        Gesture::Resize { drag } if drag.changed => effects.push(Effect::Commit {
            edit: Commit::default(),
        }),
        Gesture::DragRelationPoint { drag } if drag.changed => {
            cleanup(scene, &drag.key, &mut effects);
            effects.push(Effect::Commit {
                edit: Commit {
                    direct_routes: vec![drag.key],
                },
            });
        }
        Gesture::Lasso { start } => {
            effects.push(Effect::SetLasso(None));
            effects.push(Effect::Select(lasso(scene, view, frame(start, event.pos))));
        }
        _ => {}
    }
    effects.push(Effect::SetCursor(cursor(scene, view, event.pos)));
    (Gesture::Idle, effects)
}

fn cleanup(scene: &Scene<'_>, key: &ElementKey, effects: &mut Vec<Effect>) {
    if matches!(key, ElementKey::Message(_)) {
        return;
    }
    if let Some(e) = scene.get(key) {
        effects.extend(straightened(&e.points).into_iter().map(|index| {
            Effect::RemoveRelationPoint {
                key: key.clone(),
                index,
            }
        }));
    }
}

fn cursor(scene: &Scene<'_>, view: View, pos: Point<Screen>) -> Cursor {
    hit_test(scene, &view, pos).map_or(Cursor::Default, |hit| hit.part.cursor())
}

fn pan(
    last: Point<Doc>,
    button: PointerButton,
    pos: Point<Screen>,
    grid: Grid,
) -> (Gesture, Vec<Effect>) {
    let next = cell(grid, pos);
    let delta = next - last;
    let mut effects = vec![Effect::SetCursor(Cursor::Move)];
    if delta != Vector::new(0, 0) {
        #[allow(clippy::cast_precision_loss)] // Pan is an integer displacement in screen px.
        effects.push(Effect::Pan(Vector::new(delta.x as f32, delta.y as f32)));
    }
    (Gesture::Pan { last: next, button }, effects)
}

#[allow(clippy::cast_possible_truncation)] // Java mouse coordinates are integers.
fn cell(grid: Grid, pos: Point<Screen>) -> Point<Doc> {
    Point::new(grid.drag_cell(pos.x as i32), grid.drag_cell(pos.y as i32))
}

fn sample(last: &mut Point<Doc>, pos: Point<Screen>, grid: Grid) -> Option<Vector<Doc>> {
    let next = cell(grid, pos);
    let delta = next - *last;
    *last = next;
    let factor = i32::from(grid.get());
    (delta != Vector::new(0, 0)).then(|| {
        Vector::new(
            (delta.x / factor).saturating_mul(10),
            (delta.y / factor).saturating_mul(10),
        )
    })
}

fn snap_bend(pos: Point<Screen>, origin: Point<Doc>, view: View) -> RelPoint {
    let local = pos - view.to_screen(origin);
    let zoom = f64::from(view.grid.zoom_factor());
    RelPoint::new(
        f64::from(origin.x) + f64::from(Grid::snap_bend((f64::from(local.x) / zoom).trunc())),
        f64::from(origin.y) + f64::from(Grid::snap_bend((f64::from(local.y) / zoom).trunc())),
    )
}

fn resize(
    mut bounds: Rect<Doc>,
    direction: ResizeDirection,
    mut delta: Vector<Doc>,
    shift: bool,
) -> Rect<Doc> {
    use ResizeDirection::{E, N, Ne, Nw, S, Se, Sw, W};
    let corner = matches!(direction, Ne | Nw | Se | Sw);
    if shift && corner {
        // Same sign on both axes; horizontal wins opposite-sign ties, as in Java.
        let size = if delta.x.unsigned_abs() >= delta.y.unsigned_abs() {
            delta.x
        } else {
            delta.y
        };
        delta = Vector::new(size, size);
    }
    let axis = |location: &mut i32, extent: &mut i32, delta, leading| {
        const MIN: i32 = 20;
        if leading {
            let size = extent.saturating_sub(delta);
            if size >= MIN {
                *location = location.saturating_add(delta);
                *extent = size;
            }
        } else {
            *extent = extent.saturating_add(delta).max(MIN);
        }
    };
    if !matches!(direction, N | S) {
        axis(
            &mut bounds.origin.x,
            &mut bounds.size.width,
            delta.x,
            matches!(direction, W | Nw | Sw),
        );
    }
    if !matches!(direction, E | W) {
        axis(
            &mut bounds.origin.y,
            &mut bounds.size.height,
            delta.y,
            matches!(direction, N | Ne | Nw),
        );
    }
    bounds
}

fn select(scene: &Scene<'_>, key: Option<ElementKey>, keep: bool) -> Selection {
    let mut keys = if keep {
        scene.selection.keys.clone()
    } else {
        Vec::new()
    };
    if let Some(key) = &key {
        extend_group(scene, &mut keys, key);
    }
    Selection {
        keys,
        dominant: key,
    }
}

fn deselect(scene: &Scene<'_>, key: &ElementKey) -> Selection {
    let mut group = Vec::new();
    extend_group(scene, &mut group, key);
    let keys: Vec<_> = scene
        .selection
        .keys
        .iter()
        .filter(|key| !group.contains(key))
        .cloned()
        .collect();
    let dominant = scene
        .selection
        .dominant
        .as_ref()
        .filter(|&key| keys.contains(key))
        .or_else(|| keys.last())
        .cloned();
    Selection { keys, dominant }
}

fn extend_group(scene: &Scene<'_>, keys: &mut Vec<ElementKey>, key: &ElementKey) {
    if !keys.contains(key) {
        keys.push(key.clone());
    }
    if let Some(group) = scene.get(key).and_then(|e| e.panel.group.as_ref()) {
        for el in scene
            .elements
            .iter()
            .filter(|el| el.panel.group.as_ref() == Some(group))
        {
            if !keys.contains(&el.key) {
                keys.push(el.key.clone());
            }
        }
    }
}

fn in_tolerance(start: Point<Screen>, pos: Point<Screen>) -> bool {
    let delta = pos - start;
    (-2.0..2.0).contains(&delta.x) && (-2.0..2.0).contains(&delta.y)
}

fn frame(start: Point<Screen>, pos: Point<Screen>) -> Rect<Screen> {
    Rect::new(
        start.x.min(pos.x),
        start.y.min(pos.y),
        (pos.x - start.x).abs(),
        (pos.y - start.y).abs(),
    )
}

fn lasso(scene: &Scene<'_>, view: View, frame: Rect<Screen>) -> Selection {
    let mut keys = Vec::new();
    for e in scene.elements {
        let bounds = screen_bounds(e, view);
        if bounds.origin.x >= frame.origin.x
            && bounds.origin.y >= frame.origin.y
            && bounds.origin.x + bounds.size.width <= frame.origin.x + frame.size.width
            && bounds.origin.y + bounds.size.height <= frame.origin.y + frame.size.height
        {
            extend_group(scene, &mut keys, &e.key);
        }
    }
    let dominant = keys.last().cloned();
    Selection { keys, dominant }
}

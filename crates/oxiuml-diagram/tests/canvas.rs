//! Headless Java behavior ports: real parse, conversion, interactions and writeback.

use oxiuml_diagram::{
    Element, ElementKey as Key, ElementKind, FixedMeasure, Layout, Panel,
    apply::{ApplyReport, Canvas, apply},
    commit::{CommitResult, commit},
    geom::{Doc, Point, Screen, Vector, View},
    history::{Change as HistoryChange, Command, Direction, History, TextEditGroup},
    interact::{
        self, Commit, Effect, Gesture, InputEvent, Key as InputKey, KeyEvent, Modifiers,
        PointerButton, PointerEvent, PointerKind,
    },
    layout,
};
use oxiuml_sync::{Directives, read, write};
use oxiuml_syntax::{Parsed, SourceText, parse};

#[path = "canvas/extra.rs"]
mod extra;
#[path = "canvas/moves.rs"]
mod moves;
#[path = "canvas/routes.rs"]
mod routes;
#[path = "canvas/sticking.rs"]
mod sticking;
#[path = "canvas/styles.rs"]
mod styles;

const BOXES: &str = "classDiagram\n%% @layout A 20 20\n%% @layout B 260 20\nclass A\nclass B\n";
const ROUTE: &str = "classDiagram\n%% @layout A 20 20\n%% @layout B 260 20\n%% @size A 80 40\n%% @size B 80 40\nA --> B\n";

struct Replay {
    source: String,
    canvas: Canvas,
    view: View,
    gesture: Gesture,
    before: Option<Canvas>,
    history: History,
    reports: Vec<ApplyReport>,
    changes: Vec<oxiuml_sync::Change>,
}

impl Replay {
    fn new(source: &str) -> Self {
        let mut replay = Self {
            source: source.into(),
            canvas: Canvas::default(),
            view: View::default(),
            gesture: Gesture::Idle,
            before: None,
            history: History::default(),
            reports: Vec::new(),
            changes: Vec::new(),
        };
        assert!(replay.draw(None));
        replay
    }

    fn parsed(&self) -> (Parsed, Directives) {
        let parsed = parse(&self.source);
        let directives = read(&parsed);
        (parsed, directives)
    }

    fn draw(&mut self, previous: Option<&Layout>) -> bool {
        let next = if self.source.trim().is_empty() {
            Layout::new()
        } else {
            let (parsed, directives) = self.parsed();
            let Ok(diagram) = parsed.diagram else {
                return false;
            };
            layout(
                &diagram,
                &directives,
                previous.or_else(|| self.canvas.previous_layout()),
                &FixedMeasure,
            )
        };
        let (canvas, report) = apply(&self.canvas, next);
        self.canvas = canvas;
        self.reports.push(report);
        true
    }

    fn get(&self, key: &Key) -> &Element {
        self.canvas
            .displayed()
            .get(key)
            .unwrap_or_else(|| panic!("missing {key:?}"))
    }

    fn event(&mut self, event: InputEvent) -> Vec<Effect> {
        let (next, effects) = interact::handle(
            std::mem::take(&mut self.gesture),
            &event,
            &self.canvas.scene(),
            &self.view,
        );
        self.gesture = next;
        for effect in &effects {
            match effect {
                Effect::Pan(delta) => self.view.origin = self.view.origin + *delta,
                Effect::Zoom(grid) => self.view.grid = *grid,
                Effect::Commit { edit } => {
                    let before = self.before.take().unwrap();
                    self.finish(&before, edit, true);
                }
                Effect::MoveElements { .. }
                | Effect::Resize { .. }
                | Effect::MoveRelationPoint { .. }
                | Effect::InsertRelationPoint { .. }
                | Effect::RemoveRelationPoint { .. } => {
                    if self.before.is_none() {
                        self.before = Some(self.canvas.clone());
                    }
                    self.canvas.edit(effect);
                }
                _ => self.canvas.edit(effect),
            }
        }
        effects
    }

    fn finish(&mut self, before: &Canvas, metadata: &Commit, redraw: bool) -> CommitResult {
        let (parsed, directives) = self.parsed();
        let plan = commit(
            before,
            &self.canvas,
            parsed.diagram.as_ref().unwrap(),
            &directives,
            metadata,
        );
        self.changes.clone_from(&plan.changes);
        let edits = write(&SourceText::new(&self.source), &parsed, &plan.changes).unwrap();
        let wrote = !edits.is_empty();
        let text = TextEditGroup::new(&self.source, edits)
            .unwrap()
            .with_layouts(before.displayed().clone(), self.canvas.displayed().clone());
        text.apply(&mut self.source, Direction::Redo).unwrap();
        plan.accept(&mut self.canvas);
        self.history.push([
            HistoryChange::Code(text),
            HistoryChange::Canvas(Command::between(before, &self.canvas, &plan.canvas_only)),
        ]);
        if redraw && wrote {
            assert!(self.draw(None));
        }
        plan
    }

    fn style(&mut self, key: &Key, edit: impl FnOnce(&mut Element)) -> CommitResult {
        let before = self.canvas.clone();
        let mut element = self.get(key).clone();
        edit(&mut element);
        self.canvas.insert(element);
        self.finish(&before, &Commit::default(), true)
    }

    fn history(&mut self, direction: Direction) {
        let changes: Vec<_> = match direction {
            Direction::Undo => self.history.undo().unwrap().cloned().collect(),
            Direction::Redo => self.history.redo().unwrap().cloned().collect(),
        };
        for change in changes {
            match change {
                HistoryChange::Code(group) => {
                    group.apply(&mut self.source, direction).unwrap();
                    assert!(self.draw(group.previous_layout(direction)));
                }
                HistoryChange::Canvas(command) => command.apply(&mut self.canvas, direction),
            }
        }
    }

    fn pointer(
        &mut self,
        kind: PointerKind,
        button: PointerButton,
        pos: Point<Screen>,
        modifiers: Modifiers,
    ) -> Vec<Effect> {
        self.event(InputEvent::Pointer(PointerEvent {
            pos,
            kind,
            button,
            modifiers,
        }))
    }

    fn drag(&mut self, doc: Point<Doc>, dx: i32, dy: i32) {
        self.drag_with(
            doc,
            Vector::new(dx, dy),
            PointerButton::Left,
            Modifiers::default(),
        );
    }

    fn drag_with(
        &mut self,
        doc: Point<Doc>,
        delta: Vector<Doc>,
        button: PointerButton,
        modifiers: Modifiers,
    ) {
        let start = self.view.to_screen(doc);
        self.pointer(PointerKind::Down, button, start, modifiers);
        self.pointer(PointerKind::Move, button, start, modifiers); // establish the first cell
        let end = self.view.to_screen(doc + delta);
        self.pointer(PointerKind::Move, button, end, modifiers);
        self.pointer(PointerKind::Up, button, end, modifiers);
    }

    fn key(&mut self, key: InputKey) {
        self.event(InputEvent::Key(KeyEvent {
            key,
            modifiers: Modifiers::default(),
        }));
    }
}

fn class(name: &str) -> Key {
    Key::Class(name.into())
}
fn manual(id: u64) -> Element {
    Element {
        key: Key::Manual(id),
        kind: ElementKind::Generic,
        bounds: oxiuml_diagram::geom::Rect::new(600, 40, 80, 40),
        panel: Panel::default(),
        points: Vec::new(),
    }
}

fn body(e: &Element) -> Point<Doc> {
    e.bounds.origin + Vector::new(15, 15)
}

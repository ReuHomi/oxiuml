//! Pure input handling for a headless canvas. Apply returned effects in order before
//! passing the next event. A `Commit` closes a transaction opened by its first edit.

use crate::{
    Element, ElementKey,
    geom::{Doc, Grid, Point, Rect, RelPoint, Screen, Vector, View},
};

pub(crate) mod hit;
mod pointer;
pub(crate) mod sticking;

pub use hit::{Hit, HitPart, hit_test};
pub use pointer::{Drag, PointDrag, Press, ResizeDrag};

/// Selected elements in selection order and the primary element, if any.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    /// All selected keys, including group members.
    pub keys: Vec<ElementKey>,
    /// Element used for property inspection.
    pub dominant: Option<ElementKey>,
}

/// Current canvas state needed to interpret input.
#[derive(Clone, Copy, Debug)]
pub struct Scene<'a> {
    /// Elements in back-to-front insertion order, before applying layers.
    pub elements: &'a [Element],
    /// Current selection.
    pub selection: &'a Selection,
}

impl<'a> Scene<'a> {
    fn get(&self, key: &ElementKey) -> Option<&'a Element> {
        self.elements.iter().find(|element| &element.key == key)
    }
}

/// Keyboard modifiers relevant to canvas input.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Modifiers {
    /// Platform command modifier: Ctrl on Windows/Linux, Cmd on macOS.
    pub command: bool,
    /// Shift, which suppresses sticking and constrains corner resize.
    pub shift: bool,
}

/// Mouse button associated with a pointer event.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PointerButton {
    /// Primary button.
    Left,
    /// Pan button.
    Middle,
    /// Context-menu button.
    Right,
}

/// Mouse event phase.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PointerKind {
    /// Begin the gesture.
    Down,
    /// Hover or move a captured pointer.
    Move,
    /// End the gesture.
    Up,
}

/// Pointer input in viewport pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointerEvent {
    /// Position in the viewport.
    pub pos: Point<Screen>,
    /// Press, move, or release.
    pub kind: PointerKind,
    /// Button on press/release; ignored on move.
    pub button: PointerButton,
    /// Modifier state at this sample.
    pub modifiers: Modifiers,
}

/// Keys that perform canvas operations.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Key {
    /// Move left one cell.
    Left,
    /// Move right one cell.
    Right,
    /// Move up one cell.
    Up,
    /// Move down one cell.
    Down,
    /// Delete selection (also Backspace).
    Delete,
    /// Plus key.
    Plus,
    /// Minus key.
    Minus,
    /// Select all (with Ctrl/Cmd).
    A,
    /// Copy (with Ctrl/Cmd).
    C,
    /// Group (with Ctrl/Cmd).
    G,
    /// Ungroup (with Ctrl/Cmd).
    U,
    /// Paste (with Ctrl/Cmd).
    V,
    /// Cut (with Ctrl/Cmd).
    X,
    /// Redo (with Ctrl/Cmd).
    Y,
    /// Undo (Ctrl/Cmd); with Shift, redo.
    Z,
}

/// Key press or repeat.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct KeyEvent {
    /// Key pressed.
    pub key: Key,
    /// Modifier state at this sample.
    pub modifiers: Modifiers,
}

/// Input accepted by the gesture state machine.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InputEvent {
    /// Pointer input.
    Pointer(PointerEvent),
    /// Keyboard input.
    Key(KeyEvent),
}

/// Manual resize direction (matching the eight resize cursors).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResizeDirection {
    /// Top edge.
    N,
    /// Top-right corner.
    Ne,
    /// Right edge.
    E,
    /// Bottom-right corner.
    Se,
    /// Bottom edge.
    S,
    /// Bottom-left corner.
    Sw,
    /// Left edge.
    W,
    /// Top-left corner.
    Nw,
}

/// Cursor requested for the current pointer hit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Cursor {
    /// Empty space or lasso.
    Default,
    /// Element body or relation point.
    Hand,
    /// Relation center drag box or pan.
    Move,
    /// Bend insertion over a relation segment.
    Cross,
    /// Edge or corner resize.
    Resize(ResizeDirection),
}

/// Operation completed at a commit boundary.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Commit {
    /// Class relations directly moved or reshaped, not merely following a box.
    pub direct_routes: Vec<ElementKey>,
}

/// A canvas shortcut requiring clipboard, command or history handling by the host.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Shortcut {
    /// Delete selected elements.
    Delete,
    /// Copy selected elements (or all elements if nothing is selected).
    Copy,
    /// Cut selected elements.
    Cut,
    /// Paste elements from the clipboard.
    Paste,
    /// Add a shared group to the selection.
    Group,
    /// Remove groups from the selection.
    Ungroup,
    /// Undo the last history group.
    Undo,
    /// Redo the next history group.
    Redo,
}

/// An ordered instruction for the canvas host. Geometry edits use document units.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// Translate each listed element (including its entire path if it is a relation).
    MoveElements {
        /// Stable keys of the moved elements.
        keys: Vec<ElementKey>,
        /// Incremental displacement for this sample.
        delta: Vector<Doc>,
    },
    /// Replace one element's document bounds.
    Resize {
        /// Element to resize.
        key: ElementKey,
        /// New bounds.
        bounds: Rect<Doc>,
    },
    /// Translate one relation point without moving the other points.
    MoveRelationPoint {
        /// Relation to edit.
        key: ElementKey,
        /// Index captured at drag start.
        index: usize,
        /// Incremental displacement for this sample.
        delta: Vector<Doc>,
    },
    /// Insert one new bend.
    InsertRelationPoint {
        /// Relation to edit.
        key: ElementKey,
        /// Insertion index after the hit segment's start.
        index: usize,
        /// Bend position in absolute document coordinates, not relation-local.
        at: RelPoint,
    },
    /// Remove one existing bend.
    RemoveRelationPoint {
        /// Relation to edit.
        key: ElementKey,
        /// Current index, assuming earlier effects were applied in order.
        index: usize,
    },
    /// Replace selection.
    Select(Selection),
    /// Set the pointer cursor.
    SetCursor(Cursor),
    /// Show or clear the lasso rectangle.
    SetLasso(Option<Rect<Screen>>),
    /// Change only the viewport origin by a screen displacement.
    Pan(Vector<Screen>),
    /// Change the zoom grid, without changing document positions.
    Zoom(Grid),
    /// Execute a canvas keyboard command.
    Shortcut(Shortcut),
    /// Finish an edit, after all geometry effects for this sample.
    Commit {
        /// Information that distinguishes direct route edits from attachments.
        edit: Commit,
    },
}

/// Canvas input state. Carry this value from one sample to the next.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Gesture {
    /// No active press or drag.
    #[default]
    Idle,
    /// Button pressed; geometry has not changed.
    Pressed {
        /// Stored press target and intent.
        press: Press,
    },
    /// Moving a fixed set of elements.
    DragElements {
        /// Snap and attachment state.
        drag: Drag,
    },
    /// Resizing a single element.
    Resize {
        /// Captured key, direction and attachments.
        drag: ResizeDrag,
    },
    /// Moving an existing point or creating a bend.
    DragRelationPoint {
        /// Captured relation and point index.
        drag: PointDrag,
    },
    /// Dragging a selection frame.
    Lasso {
        /// Press point in screen coordinates.
        start: Point<Screen>,
    },
    /// Panning the view without editing the document.
    Pan {
        /// Most recent snapped viewport point.
        last: Point<Doc>,
        /// Button that initiated this gesture.
        button: PointerButton,
    },
}

/// Interpret one event without mutating the scene or view.
#[must_use]
pub fn handle(
    gesture: Gesture,
    event: &InputEvent,
    scene: &Scene<'_>,
    view: &View,
) -> (Gesture, Vec<Effect>) {
    match event {
        InputEvent::Pointer(event) => pointer::handle(gesture, *event, scene, *view),
        InputEvent::Key(event) if gesture == Gesture::Idle => (gesture, key(*event, scene, *view)),
        InputEvent::Key(_) => (gesture, Vec::new()),
    }
}

fn key(event: KeyEvent, scene: &Scene<'_>, view: View) -> Vec<Effect> {
    let delta = match event.key {
        Key::Left => Vector::new(-10, 0),
        Key::Right => Vector::new(10, 0),
        Key::Up => Vector::new(0, -10),
        Key::Down => Vector::new(0, 10),
        Key::Plus | Key::Minus => {
            let amount = if event.key == Key::Plus { 1 } else { -1 };
            return Grid::new(view.grid.get().saturating_add_signed(amount))
                .map(Effect::Zoom)
                .into_iter()
                .collect();
        }
        Key::A if event.modifiers.command => {
            return vec![Effect::Select(Selection {
                keys: scene
                    .elements
                    .iter()
                    .map(|element| element.key.clone())
                    .collect(),
                dominant: scene.selection.dominant.clone(),
            })];
        }
        key => {
            return shortcut(key, event.modifiers)
                .map(Effect::Shortcut)
                .into_iter()
                .collect();
        }
    };
    let keys = if scene.selection.keys.is_empty() {
        scene
            .elements
            .iter()
            .map(|element| element.key.clone())
            .collect()
    } else {
        scene.selection.keys.clone()
    };
    if keys.is_empty() {
        return Vec::new();
    }
    let mut effects = sticking::translate(
        scene,
        &keys,
        &sticking::capture(scene, &keys, &keys),
        delta,
        event.modifiers.shift,
        view.grid,
    );
    let direct_routes = scene
        .selection
        .keys
        .iter()
        .filter(|key| {
            scene
                .get(key)
                .is_some_and(|e| e.kind == crate::ElementKind::Relation)
        })
        .cloned()
        .collect();
    effects.push(Effect::Commit {
        edit: Commit { direct_routes },
    });
    effects
}

fn shortcut(key: Key, modifiers: Modifiers) -> Option<Shortcut> {
    if key == Key::Delete {
        return Some(Shortcut::Delete);
    }
    if !modifiers.command {
        return None;
    }
    Some(match key {
        Key::C => Shortcut::Copy,
        Key::G => Shortcut::Group,
        Key::U => Shortcut::Ungroup,
        Key::V => Shortcut::Paste,
        Key::X => Shortcut::Cut,
        Key::Y => Shortcut::Redo,
        Key::Z if modifiers.shift => Shortcut::Redo,
        Key::Z => Shortcut::Undo,
        _ => return None,
    })
}

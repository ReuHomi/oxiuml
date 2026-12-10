//! One linear, grouped undo/redo history per Mermaid document.

use oxiuml_sync::{SyncError, TextEdit};

use crate::{
    Element, ElementKey, Layout,
    apply::{Canvas, CanvasEdit, EditAspect, differences},
    interact::Selection,
};

/// Direction of a history replay.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Direction {
    /// Reverse a group.
    Undo,
    /// Reapply a group.
    Redo,
}

/// Reversible UTF-8 replacements for one edit (or one batch of writeback edits).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextEditGroup {
    forward: Vec<TextEdit>,
    backward: Vec<TextEdit>,
    previous: Option<Box<[Layout; 2]>>,
}

impl TextEditGroup {
    /// Capture the inverse of sequential replacements without mutating `source`.
    ///
    /// # Errors
    /// Returns [`SyncError::InvalidRange`] for a replacement that cannot be applied.
    pub fn new(source: &str, forward: Vec<TextEdit>) -> Result<Self, SyncError> {
        let mut text = source.to_owned();
        let mut backward = Vec::with_capacity(forward.len());
        for edit in &forward {
            let removed = text
                .get(edit.range.clone())
                .ok_or(SyncError::InvalidRange)?
                .to_owned();
            let end = edit
                .range
                .start
                .checked_add(edit.text.len())
                .ok_or(SyncError::InvalidRange)?;
            backward.push(TextEdit {
                range: edit.range.start..end,
                text: removed,
            });
            edit.apply(&mut text)?;
        }
        backward.reverse();
        Ok(Self {
            forward,
            backward,
            previous: None,
        })
    }

    /// Retain each side's layout input for undo/redo of directives which
    /// override remembered placement (e.g. the first `@layout` for a box).
    #[must_use]
    pub fn with_layouts(mut self, before: Layout, after: Layout) -> Self {
        self.previous = Some(Box::new([before, after]));
        self
    }

    /// Matching previous-layout input to use when redrawing this source version.
    #[must_use]
    pub fn previous_layout(&self, direction: Direction) -> Option<&Layout> {
        self.previous
            .as_ref()
            .map(|layouts| &layouts[usize::from(direction == Direction::Redo)])
    }

    /// Apply the group atomically, rejecting text that does not match the expected spans.
    ///
    /// # Errors
    /// Returns [`SyncError::StaleParse`] for mismatched text or
    /// [`SyncError::InvalidRange`] for invalid UTF-8 byte ranges.
    pub fn apply(&self, source: &mut String, direction: Direction) -> Result<(), SyncError> {
        let (edits, expected) = match direction {
            Direction::Undo => (&self.backward, &self.forward),
            Direction::Redo => (&self.forward, &self.backward),
        };
        let mut updated = source.clone();
        for (edit, expected) in edits.iter().zip(expected.iter().rev()) {
            if updated
                .get(edit.range.clone())
                .ok_or(SyncError::InvalidRange)?
                != expected.text
            {
                return Err(SyncError::StaleParse);
            }
            edit.apply(&mut updated)?;
        }
        *source = updated;
        Ok(())
    }
}

/// A keyed inverse canvas edit, restricted to aspects without a source form.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Command {
    entries: Vec<Entry>,
    before_selection: Selection,
    after_selection: Selection,
}

#[derive(Clone, Debug, PartialEq)]
struct Entry {
    key: ElementKey,
    aspects: Vec<EditAspect>,
    before: Option<(usize, Element)>,
    after: Option<(usize, Element)>,
}

impl Command {
    /// Capture manual element changes and specified canvas-only generated aspects
    /// of one transaction. Geometry includes all edited attachment points.
    #[must_use]
    pub fn between(before: &Canvas, after: &Canvas, canvas_only: &[CanvasEdit]) -> Self {
        let old = before.displayed().elements();
        let new = after.displayed().elements();
        let mut keys: Vec<_> = old
            .iter()
            .chain(new)
            .filter_map(|e| matches!(e.key, ElementKey::Manual(_)).then_some(&e.key))
            .chain(canvas_only.iter().map(|edit| &edit.key))
            .collect();
        keys.sort_unstable();
        keys.dedup();
        let snapshot = |elements: &[Element], key| {
            elements
                .iter()
                .enumerate()
                .find(|(_, e)| &e.key == key)
                .map(|(i, e)| (i, e.clone()))
        };
        let entries = keys
            .into_iter()
            .filter_map(|key| {
                let before = snapshot(old, key);
                let after = snapshot(new, key);
                let aspects = if matches!(key, ElementKey::Manual(_)) {
                    before.as_ref().map_or_else(Vec::new, |(_, e)| {
                        differences(e, after.as_ref().map(|(_, next)| next))
                            .into_iter()
                            .map(|edit| edit.aspect)
                            .collect()
                    })
                } else {
                    canvas_only
                        .iter()
                        .filter(|edit| &edit.key == key)
                        .map(|e| e.aspect)
                        .collect()
                };
                (before.as_ref().map(|(_, e)| e) != after.as_ref().map(|(_, e)| e)).then(|| Entry {
                    key: key.clone(),
                    aspects,
                    before,
                    after,
                })
            })
            .collect();
        Self {
            entries,
            before_selection: before.selection.clone(),
            after_selection: after.selection.clone(),
        }
    }

    /// A transaction without canvas state changes does not need a history entry.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Replay by key. Do not resurrect generated elements removed by code; do
    /// restore a canvas-deleted generated element if it still belongs to the drawing.
    pub fn apply(&self, canvas: &mut Canvas, direction: Direction) {
        let mut adds = Vec::new();
        for entry in &self.entries {
            let snapshot = match direction {
                Direction::Undo => &entry.before,
                Direction::Redo => &entry.after,
            };
            match (snapshot, canvas.displayed().get(&entry.key)) {
                (None, _) => {
                    canvas.remove(&entry.key);
                }
                (Some((i, element)), None) if canvas.can_restore(&entry.key) => {
                    adds.push((*i, element.clone()));
                }
                (Some((_, snapshot)), Some(current)) => {
                    let next = merge(current.clone(), snapshot, &entry.aspects);
                    canvas.insert(next);
                }
                (Some(_), None) => {}
            }
        }
        adds.sort_by_key(|(i, _)| *i);
        for (i, element) in adds {
            canvas.restore(i, element);
        }
        canvas.reselect(match direction {
            Direction::Undo => self.before_selection.clone(),
            Direction::Redo => self.after_selection.clone(),
        });
    }
}

fn merge(mut element: Element, snapshot: &Element, aspects: &[EditAspect]) -> Element {
    for aspect in aspects {
        match aspect {
            EditAspect::Position => element.bounds.origin = snapshot.bounds.origin,
            EditAspect::Size => element.bounds.size = snapshot.bounds.size,
            EditAspect::Path => {
                element.bounds = snapshot.bounds;
                element.points.clone_from(&snapshot.points);
            }
            EditAspect::Font => element.panel.font_size = snapshot.panel.font_size,
            EditAspect::Fill => element.panel.bg = snapshot.panel.bg,
            EditAspect::Stroke => element.panel.fg = snapshot.panel.fg,
            EditAspect::Panel => {
                let (font, fill, stroke) =
                    (element.panel.font_size, element.panel.bg, element.panel.fg);
                element.panel.clone_from(&snapshot.panel);
                element.panel.font_size = font;
                element.panel.bg = fill;
                element.panel.fg = stroke;
            }
            EditAspect::Deleted => {}
        }
    }
    element
}

/// A source edit or a command for state the source does not represent.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// Text updates; redraw after replay.
    Code(TextEditGroup),
    /// Keyed canvas edits.
    Canvas(Command),
}

/// Undo/redo stack local to a document, independent of layout invalidation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct History {
    groups: Vec<Vec<Change>>,
    position: usize,
}

impl History {
    /// Record already applied changes as one operation, dropping the redo branch.
    pub fn push(&mut self, changes: impl IntoIterator<Item = Change>) {
        let group: Vec<_> = changes
            .into_iter()
            .filter(|change| match change {
                Change::Code(group) => !group.forward.is_empty(),
                Change::Canvas(command) => !command.is_empty(),
            })
            .collect();
        if !group.is_empty() {
            self.groups.truncate(self.position);
            self.groups.push(group);
            self.position = self.groups.len();
        }
    }

    /// Whether there is an applied group to undo.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.position > 0
    }

    /// Whether there is an undone group to redo.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.position < self.groups.len()
    }

    fn replay_index(&self, direction: Direction) -> Option<usize> {
        match direction {
            Direction::Undo => self.position.checked_sub(1),
            Direction::Redo => self.can_redo().then_some(self.position),
        }
    }

    /// Borrow the next group in replay order without moving the history position.
    #[must_use]
    pub fn peek(&self, direction: Direction) -> Option<impl Iterator<Item = &Change>> {
        let mut changes = self.groups[self.replay_index(direction)?].iter();
        Some(std::iter::from_fn(move || match direction {
            Direction::Undo => changes.next_back(),
            Direction::Redo => changes.next(),
        }))
    }

    /// Move the history position after successful replay. Do nothing if there is no group.
    pub fn advance(&mut self, direction: Direction) {
        if let Some(index) = self.replay_index(direction) {
            self.position = index + usize::from(direction == Direction::Redo);
        }
    }

    /// Move back one group. The host must replay the returned changes in reverse
    /// order with [`Direction::Undo`], redrawing after a code entry.
    #[must_use]
    pub fn undo(&mut self) -> Option<impl Iterator<Item = &Change>> {
        let index = self.replay_index(Direction::Undo)?;
        self.advance(Direction::Undo);
        Some(self.groups[index].iter().rev())
    }

    /// Move forward one group. The host must replay the returned changes in order
    /// with [`Direction::Redo`], redrawing after a code entry.
    #[must_use]
    pub fn redo(&mut self) -> Option<impl Iterator<Item = &Change>> {
        let index = self.replay_index(Direction::Redo)?;
        self.advance(Direction::Redo);
        Some(self.groups[index].iter())
    }
}

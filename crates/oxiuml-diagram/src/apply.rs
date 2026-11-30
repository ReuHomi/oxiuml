//! Keyed redraw and the editable canvas snapshot.

use std::collections::BTreeMap;

use oxiuml_syntax::NodeName;

use crate::{
    Element, ElementKey, ElementKind, FixedMeasure, Layout,
    geom::{Doc, Point, RelPoint, Vector},
    interact::{Effect, Scene, Selection},
    relation_bounds::{LabelMetrics, normalize},
};

/// Canvas state for one document. View and history are independent of redraw.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Canvas {
    displayed: Layout,
    drawn: Layout,
    prior_empty: Option<Layout>,
    initialized: bool,
    /// Current selection, retained by key on redraw.
    pub selection: Selection,
}

impl Canvas {
    /// Current geometry and panels in drawing order.
    #[must_use]
    pub fn displayed(&self) -> &Layout {
        &self.displayed
    }

    /// Previous layout for the next conversion. Use this after a successful
    /// parse, and leave the canvas alone after a failed parse.
    #[must_use]
    pub fn previous_layout(&self) -> Option<&Layout> {
        self.prior_empty
            .as_ref()
            .or_else(|| self.initialized.then_some(&self.displayed))
    }

    /// Borrow the interaction scene for one input sample.
    #[must_use]
    pub fn scene(&self) -> Scene<'_> {
        Scene {
            elements: self.displayed.elements(),
            selection: &self.selection,
        }
    }

    /// Add or replace an element by key. The redraw baseline is unchanged.
    pub fn insert(&mut self, mut element: Element) -> Option<Element> {
        self.normalize(&mut element);
        self.displayed.insert(element)
    }

    /// Remove an element, including its selection.
    pub fn remove(&mut self, key: &ElementKey) -> Option<Element> {
        let removed = self.displayed.remove(key);
        retain_selection(&mut self.selection, &self.displayed);
        removed
    }

    /// Apply the document and selection portions of an interaction effect.
    /// The host handles view, clipboard, cursor, lasso and commit effects.
    pub fn edit(&mut self, effect: &Effect) {
        match effect {
            Effect::Select(selection) => self.selection.clone_from(selection),
            Effect::MoveElements { keys, delta } => {
                for key in keys {
                    if let Some(e) = self.displayed.get_mut(key) {
                        e.bounds.origin = e.bounds.origin + *delta;
                    }
                }
            }
            Effect::Resize { key, bounds } => {
                if let Some(e) = self.displayed.get_mut(key) {
                    e.bounds = *bounds;
                }
            }
            Effect::MoveRelationPoint { key, index, delta } => {
                self.edit_points(key, |points, _| {
                    if let Some(point) = points.get_mut(*index) {
                        point.x += f64::from(delta.x);
                        point.y += f64::from(delta.y);
                    }
                });
            }
            Effect::InsertRelationPoint { key, index, at } => {
                self.edit_points(key, |points, origin| {
                    if *index > 0 && *index < points.len() {
                        points.insert(
                            *index,
                            RelPoint::new(at.x - f64::from(origin.x), at.y - f64::from(origin.y)),
                        );
                    }
                });
            }
            Effect::RemoveRelationPoint { key, index } => self.edit_points(key, |points, _| {
                if *index > 0 && *index < points.len().saturating_sub(1) {
                    points.remove(*index);
                }
            }),
            _ => {}
        }
    }

    fn edit_points(&mut self, key: &ElementKey, edit: impl FnOnce(&mut Vec<RelPoint>, Point<Doc>)) {
        let Some(mut element) = self.displayed.get(key).cloned() else {
            return;
        };
        if element.kind != ElementKind::Relation {
            return;
        }
        edit(&mut element.points, element.bounds.origin);
        self.insert(element);
    }

    fn normalize(&self, element: &mut Element) {
        if element.kind == ElementKind::Relation {
            if let Some(labels) = self.displayed.relation_labels.get(&element.key) {
                normalize(element, labels);
            } else {
                normalize(
                    element,
                    &LabelMetrics::measure(&element.panel, &FixedMeasure),
                );
            }
        }
    }

    /// Rebase a legacy whole-element pan into a displacement. Call only for a
    /// known viewport pan, never for keyboard or pointer element moves.
    /// Returns a document displacement for the host to apply to the view.
    pub fn absorb_whole_move(&mut self, before: &Self) -> Option<Vector<Doc>> {
        let delta = whole_shift(
            &box_positions(before.displayed()),
            &box_positions(self.displayed()),
        )?;
        let reverse = Point::<Doc>::new(0, 0) - Point::new(delta.x, delta.y);
        let keys: Vec<_> = self
            .displayed
            .elements()
            .iter()
            .map(|e| e.key.clone())
            .collect();
        self.edit(&Effect::MoveElements {
            keys,
            delta: reverse,
        });
        Some(delta)
    }

    /// Whether closing would discard manual elements or unwritten generated edits.
    #[must_use]
    pub fn has_canvas_only_edits(&self) -> bool {
        self.displayed.elements().iter().any(|e| manual(&e.key))
            || !self.canvas_only_edits().is_empty()
    }

    /// Unwritten changes to generated elements since the last draw or source commit.
    /// Manual elements are kept on redraw; use [`Self::has_canvas_only_edits`] for close warnings.
    #[must_use]
    pub fn canvas_only_edits(&self) -> Vec<CanvasEdit> {
        self.drawn
            .elements()
            .iter()
            .flat_map(|old| differences(old, self.displayed.get(&old.key)))
            .collect()
    }

    /// Rebase persisted aspects after a successful save, without changing the
    /// displayed elements. Unsupported edits remain dirty.
    pub fn remember_saved(&mut self, reopened: &Layout) {
        self.displayed.fixed.clone_from(&reopened.fixed);
        for edit in self.canvas_only_edits() {
            let Some((saved, shown)) = reopened.get(&edit.key).zip(self.displayed.get(&edit.key))
            else {
                continue;
            };
            if same(saved, shown, edit.aspect) {
                self.accept(&edit.key, edit.aspect);
            }
        }
    }

    pub(crate) fn can_restore(&self, key: &ElementKey) -> bool {
        manual(key) || self.drawn.get(key).is_some()
    }

    pub(crate) fn restore(&mut self, i: usize, mut element: Element) {
        self.normalize(&mut element);
        self.displayed.insert_at(i, element);
    }

    pub(crate) fn reselect(&mut self, selection: Selection) {
        self.selection = selection;
        retain_selection(&mut self.selection, &self.displayed);
    }

    pub(crate) fn accept(&mut self, key: &ElementKey, aspect: EditAspect) {
        let (Some(old), Some(current)) = (self.drawn.get_mut(key), self.displayed.get(key)) else {
            return;
        };
        match aspect {
            EditAspect::Position => old.bounds.origin = current.bounds.origin,
            EditAspect::Size => old.bounds.size = current.bounds.size,
            EditAspect::Path => {
                old.bounds = current.bounds;
                old.points.clone_from(&current.points);
            }
            EditAspect::Font => old.panel.font_size = current.panel.font_size,
            EditAspect::Fill => old.panel.bg = current.panel.bg,
            EditAspect::Stroke => old.panel.fg = current.panel.fg,
            EditAspect::Panel | EditAspect::Deleted => {}
        }
    }
}

/// Aspect of a generated element that the source did not preserve.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EditAspect {
    /// Top-left change.
    Position,
    /// Width or height change.
    Size,
    /// Absolute relation path change.
    Path,
    /// Font override change.
    Font,
    /// Background change.
    Fill,
    /// Foreground change.
    Stroke,
    /// Other panel settings or text changed.
    Panel,
    /// A generated element was removed from the canvas.
    Deleted,
}

/// Identity and aspect of a discarded edit; suitable for status reporting.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CanvasEdit {
    /// Edited generated element.
    pub key: ElementKey,
    /// Edited aspect.
    pub aspect: EditAspect,
}

/// Result of replacing the displayed generated elements.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ApplyReport {
    /// Canvas-only edits which the new layout did not retain (#112).
    pub lost: Vec<CanvasEdit>,
}

/// Replace generated data with the new layout, preserving manual elements and
/// selection by key. Normalize relations without changing their absolute points.
#[must_use]
pub fn apply(previous: &Canvas, new_layout: Layout) -> (Canvas, ApplyReport) {
    let mut next: Layout = previous
        .displayed
        .elements()
        .iter()
        .filter(|e| manual(&e.key))
        .cloned()
        .collect();
    for mut e in new_layout.elements().iter().cloned() {
        if e.kind == ElementKind::Relation {
            if let Some(labels) = new_layout.relation_labels.get(&e.key) {
                normalize(&mut e, labels);
            } else {
                let labels = LabelMetrics::measure(&e.panel, &FixedMeasure);
                normalize(&mut e, &labels);
            }
        }
        next.insert(e);
    }
    let emptied = new_layout.elements().iter().all(|e| manual(&e.key));
    next.fixed = new_layout.fixed;
    next.skipped = new_layout.skipped;
    next.warnings = new_layout.warnings;
    next.relation_labels = new_layout.relation_labels;
    let lost = previous
        .canvas_only_edits()
        .into_iter()
        .filter(|edit| {
            let before = previous.displayed.get(&edit.key);
            let after = next.get(&edit.key);
            match (before, after) {
                (None, None) => false,
                (Some(a), Some(b)) => !same(a, b, edit.aspect),
                _ => true,
            }
        })
        .collect();
    let drawn = next
        .elements()
        .iter()
        .filter(|e| !manual(&e.key))
        .cloned()
        .collect();
    let mut selection = previous.selection.clone();
    retain_selection(&mut selection, &next);
    let prior_empty = if emptied {
        previous.previous_layout().cloned()
    } else {
        None
    };
    (
        Canvas {
            displayed: next,
            drawn,
            selection,
            prior_empty,
            initialized: previous.initialized || !emptied,
        },
        ApplyReport { lost },
    )
}

fn manual(key: &ElementKey) -> bool {
    matches!(key, ElementKey::Manual(_))
}

fn retain_selection(selection: &mut Selection, layout: &Layout) {
    selection.keys.retain(|key| layout.get(key).is_some());
    if selection
        .dominant
        .as_ref()
        .is_some_and(|key| !selection.keys.contains(key))
    {
        selection.dominant = selection.keys.last().cloned();
    }
}

pub(crate) fn differences(old: &Element, now: Option<&Element>) -> Vec<CanvasEdit> {
    use EditAspect::{Deleted, Fill, Font, Panel, Path, Position, Size, Stroke};
    let aspects: &[EditAspect] = match now {
        None => &[Deleted],
        Some(e) if e.kind == ElementKind::Relation => &[Path, Font, Fill, Stroke, Panel],
        Some(_) => &[Position, Size, Font, Fill, Stroke, Panel],
    };
    aspects
        .iter()
        .copied()
        .filter(|&aspect| now.is_none_or(|e| !same(old, e, aspect)))
        .map(|aspect| CanvasEdit {
            key: old.key.clone(),
            aspect,
        })
        .collect()
}

fn same(a: &Element, b: &Element, aspect: EditAspect) -> bool {
    match aspect {
        EditAspect::Position => a.bounds.origin == b.bounds.origin,
        EditAspect::Size => a.bounds.size == b.bounds.size,
        EditAspect::Path => absolute_points(a).eq(absolute_points(b)),
        EditAspect::Font => a.panel.font_size == b.panel.font_size,
        EditAspect::Fill => a.panel.bg == b.panel.bg,
        EditAspect::Stroke => a.panel.fg == b.panel.fg,
        EditAspect::Panel => {
            let mut panel = a.panel.clone();
            panel.font_size = b.panel.font_size;
            panel.bg.clone_from(&b.panel.bg);
            panel.fg.clone_from(&b.panel.fg);
            a.kind == b.kind && panel == b.panel
        }
        EditAspect::Deleted => false,
    }
}

pub(crate) fn absolute_points(e: &Element) -> impl Iterator<Item = RelPoint> + '_ {
    e.points.iter().map(|p| {
        RelPoint::new(
            p.x + f64::from(e.bounds.origin.x),
            p.y + f64::from(e.bounds.origin.y),
        )
    })
}

/// Source layout name for a class or participant box; whitespace cannot be written.
#[must_use]
pub fn layout_name(key: &ElementKey) -> Option<&NodeName> {
    match key {
        ElementKey::Class(name) | ElementKey::Participant(name)
            if !name.as_str().is_empty() && !name.as_str().chars().any(char::is_whitespace) =>
        {
            Some(name)
        }
        _ => None,
    }
}

/// Tracked class and participant box positions in document coordinates.
#[must_use]
pub fn box_positions(layout: &Layout) -> BTreeMap<NodeName, Point<Doc>> {
    layout
        .elements()
        .iter()
        .filter_map(|e| Some((layout_name(&e.key)?.clone(), e.bounds.origin)))
        .collect()
}

/// The same nonzero delta for the same nonempty set of tracked box names.
/// This detects a legacy uniform shift but does not infer its intent.
#[must_use]
pub fn whole_shift(
    before: &BTreeMap<NodeName, Point<Doc>>,
    after: &BTreeMap<NodeName, Point<Doc>>,
) -> Option<Vector<Doc>> {
    if before.len() != after.len() {
        return None;
    }
    let (name, first) = after.first_key_value()?;
    let shift = *first - *before.get(name)?;
    (shift != Vector::new(0, 0)
        && after
            .iter()
            .all(|(name, &now)| before.get(name).is_some_and(|&old| now - old == shift)))
    .then_some(shift)
}

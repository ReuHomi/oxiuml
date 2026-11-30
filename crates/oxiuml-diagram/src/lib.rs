//! Diagram elements, layout, interaction and history.
//!
//! Specification: `docs/design/05-architecture.md`.

#![forbid(unsafe_code)]

pub mod apply;
pub mod commit;
pub mod element;
pub mod geom;
pub mod history;
pub mod interact;
pub mod layout;
pub mod measure;
pub mod panel;
mod relation_bounds;

pub use element::{Element, ElementKey, ElementKind, Layout, StatementId};
pub use layout::{LayoutWarning, SkipReason, Skipped, layout};
pub use measure::{FixedMeasure, TextMeasure};
pub use panel::Panel;

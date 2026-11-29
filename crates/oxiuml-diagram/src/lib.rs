//! Diagram elements, layout, interaction and history.
//!
//! Specification: `docs/design/05-architecture.md`.

#![forbid(unsafe_code)]

pub mod element;
pub mod geom;
pub mod layout;
pub mod measure;
pub mod panel;

pub use element::{Element, ElementKey, ElementKind, Layout, StatementId};
pub use layout::{LayoutWarning, SkipReason, Skipped, layout};
pub use measure::{FixedMeasure, TextMeasure};
pub use panel::Panel;

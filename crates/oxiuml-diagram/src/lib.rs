//! Diagram elements, layout, interaction and history.
//!
//! Specification: `docs/design/05-architecture.md`.

#![forbid(unsafe_code)]

pub mod element;
pub mod geom;
pub mod measure;
pub mod panel;

pub use element::{Element, ElementKey, ElementKind, Layout, StatementId};
pub use panel::Panel;

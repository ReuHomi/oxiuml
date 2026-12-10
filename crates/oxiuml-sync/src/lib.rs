//! Read Mermaid canvas directives and write them back as source edits.
#![forbid(unsafe_code)]

mod grammar;
mod reader;
mod text;
mod types;
mod writer;

pub use reader::{class_style_after_reset, positional_style_lines, read, renames};
pub use text::{EditableText, TextSlot, editable_text};
pub use types::*;
pub use writer::write;

//! Read Mermaid canvas directives and write them back as source edits.
#![forbid(unsafe_code)]

mod grammar;
mod reader;
mod types;
mod writer;

pub use reader::{read, renames};
pub use types::*;
pub use writer::write;

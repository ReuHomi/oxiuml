# easy-uml-rs (oxiuml)

A Rust rewrite of [easy-uml](https://github.com/ReuHomi/easy-uml), a Mermaid class and sequence diagram editor with a UMLet-style canvas. **oxiuml** is the working name; the final name is undecided.

**Status: pre-alpha.** Design and implementation are in progress. The commands and features below describe the planned application, not a released build.

## Planned features

- Write Mermaid in the left pane and refine the diagram on the right. Attached lines follow the nodes you move.
- Keep source and canvas in sync. A single `.mmd` file holds both the diagram and manual layout changes.
- Edit offline in one native executable. The egui shell offers native file dialogs and English and Korean UI text, with English as the default.
- Export PNG, JPG, SVG, or PDF. Check, parse, render, and lay out diagrams from the command line.

## Build

From the workspace root, use the Rust toolchain and Cargo:

```sh
cargo build --release
```

## Command line

From the [architecture specification](<docs/design/05-architecture.md#6-command-line-interface>):

```text
oxiuml [FILES]...                         Open the GUI. Open FILES as tabs.
oxiuml check <FILE>                       Parse. Print diagnostics. Exit code 0 or 1.
oxiuml parse <FILE> [--pretty]            Print the model as JSON (schema 1).
oxiuml render <FILE> -o <OUT> [--scale N] Export. The extension of OUT selects PNG, JPG, SVG, or PDF.
oxiuml layout <FILE> [--write]            Print the element list. With --write, add @layout for all boxes.
Global options: --lang <en|ko>, --quiet, --version, --help
```

Use `-` as `FILE` to read stdin. Where `-o` applies, `-o -` writes to stdout (SVG and JSON only). Diagnostics go to stderr as `FILE:LINE:COLUMN: message`. Exit codes: `0` success, `1` diagnostics, `2` usage error, `3` I/O error.

## Workspace layout

| Path | Role |
| --- | --- |
| `crates/oxiuml-syntax` | Mermaid parser and typed model with source spans |
| `crates/oxiuml-sync` | Comment directives and source edits |
| `crates/oxiuml-diagram` | Layout, interaction, and document history |
| `crates/oxiuml-render` | Drawing, text measurement, and export |
| `crates/oxiuml` | GUI, CLI, files, settings, and translations |
| [Design specifications](<docs/design/>) | Architecture and product specifications |
| [Reference data](<docs/design/ref/>) | Output from the original program for tests |
| [Original easy-uml](<_ref/easy-uml/>) | Read-only reference source |

## License and credits

This project is licensed under **GPL-3.0-or-later**.

- [easy-uml](https://github.com/ReuHomi/easy-uml), by Dankook University's 2026-2 Software Engineering Team 3, is the original application.
- [UMLet](https://www.umlet.com/) (GPL-3) is the basis of the original canvas and its diagram conventions.
- [merman](https://crates.io/crates/merman-core) (MIT or Apache-2.0) provides the Rust implementation of Mermaid semantics.
- [Mermaid](https://mermaid.js.org/) defines the diagram language.

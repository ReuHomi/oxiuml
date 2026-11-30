# easy-uml-rs (oxiuml)

A Rust rewrite of [easy-uml](https://github.com/ReuHomi/easy-uml), a Mermaid class and sequence diagram editor with a UMLet-style canvas. **oxiuml** is the working name; the final name is undecided.

**Status: alpha.** All planned features work on Windows. macOS and Linux builds pass CI but have no manual check yet. The product name is not final.

## Features

- Write Mermaid `classDiagram` or `sequenceDiagram` code on the left. The diagram appears on the right after 0.3 s.
- Drag boxes, resize them, bend lines, change colors and font sizes. Attached lines follow the boxes. Each canvas edit becomes one line in the code (`%% @layout`, `@size`, `@font`, `@route`, `@style`, or a Mermaid `style` statement).
- Double-click a class name, member or participant label to edit it on the canvas. A rename moves the related layout lines.
- Save one `.mmd` file. It opens again with the same picture.
- Export PNG, JPG, SVG or PDF.
- English and Korean UI (Settings > Language). English is the default.
- One executable. No Java, no Node.js, no network.

The diagram drawing matches the original easy-uml program: the layout of all 12 reference diagrams matches element by element, and the drawings pass a pixel comparison with the original PNG files. See [Verification](<docs/design/06-verification.md>).

## Install

Download a package from the GitHub Releases page, extract it, and run `oxiuml`. See [Install](<docs/install.md>).

| | Original easy-uml (Windows ZIP) | oxiuml |
| --- | ---: | ---: |
| Download size | 143 MB | 5.4 MB |
| Startup to first frame | not measured (JVM + Node) | 281 ms |
| Parse and lay out 50 classes | 3 s limit in its tests | 1.9 ms |

Details: [Performance](<docs/performance.md>).

## Build

```sh
cargo build --release
```

The executable is `target/release/oxiuml` (or `oxiuml.exe`). To make a release package, run `scripts/package.ps1` on Windows or `scripts/package.sh` on macOS and Linux.
## Command line

The same executable has a command line interface ([specification](<docs/design/05-architecture.md#6-command-line-interface>)):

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

## License and credits

This project is licensed under **GPL-3.0-or-later**.

- [easy-uml](https://github.com/ReuHomi/easy-uml), by Dankook University's 2026-2 Software Engineering Team 3, is the original application.
- [UMLet](https://www.umlet.com/) (GPL-3) is the basis of the original canvas and its diagram conventions.
- [merman](https://crates.io/crates/merman-core) (MIT or Apache-2.0) provides the Rust implementation of Mermaid semantics.
- [Mermaid](https://mermaid.js.org/) defines the diagram language.

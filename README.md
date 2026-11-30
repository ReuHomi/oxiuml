# oxiuml (easy-uml-rs-rewrite)

Draw UML with Mermaid code. Refine it by hand. Keep both in one file.

[![CI](https://github.com/ReuHomi/oxiuml/actions/workflows/ci.yml/badge.svg)](https://github.com/ReuHomi/oxiuml/actions/workflows/ci.yml)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg)](LICENSE)

[한국어](README.ko.md)

![oxiuml: Mermaid code on the left, the diagram on the right](docs/images/screenshot.png)

## Features

- Class and sequence diagrams from Mermaid code. The diagram is drawn again 0.3 s after you stop typing.
- Lines stay attached when you drag boxes.
- Every canvas edit becomes one line of code: position, size, font size, color, and line bends.
- Edit class names, members and participant labels directly on the canvas. A rename keeps the layout.
- One undo history for the code and the canvas.
- Export PNG, JPG, SVG and PDF.
- English and Korean user interface.
- One executable. No Java, no Node.js, no network access.

## Install

Download a package from the Releases page, extract it, and run `oxiuml`. See [docs/install.md](docs/install.md).

|                                  | easy-uml (Java + Node.js) |  oxiuml |
| -------------------------------- | ------------------------: | ------: |
| Windows download                 |                    143 MB |  5.4 MB |
| Start to first frame             |                         — |  281 ms |
| Parse and lay out 50 classes     |      3 s limit in tests   |  1.9 ms |

Measurement details: [docs/performance.md](docs/performance.md).

To build from source:

```sh
cargo build --release
```

## Usage

Write Mermaid code in the left pane. The diagram appears on the right. Edit the diagram with the mouse; the code follows.

| On the canvas                         | Line added or changed in the code   |
| ------------------------------------- | ----------------------------------- |
| Drag a box                            | `%% @layout Name x y`               |
| Resize a box                          | `%% @size Name width height`        |
| Change the font size (right-click)    | `%% @font Name 18`                  |
| Change a class color (right-click)    | `style Name fill:#…,stroke:#…`      |
| Change a sequence element color       | `%% @style …`                       |
| Bend a line or move its end           | `%% @route …`                       |
| "Reset to Automatic Route" (right-click a line) | the `@route` line is removed |
| Double-click a name or member         | the text in the code changes        |

Shortcuts (Cmd on macOS): `Ctrl+N` new, `Ctrl+O` open, `Ctrl+S` save, `Ctrl+Shift+S` save as, `Ctrl+E` export, `Ctrl+W` close, `Ctrl+Z` undo, `Ctrl+Y` redo, `Ctrl+F` search, `Ctrl`+mouse wheel zoom. Hold `Shift` while dragging to move a box without its lines.

Language: **Settings > Language**, or `--lang ko` on the command line.

## File format

A diagram is one UTF-8 `.mmd` file with Mermaid code. Manual changes are stored as Mermaid comments (`%%`) or standard `style` statements:

```mermaid
classDiagram
  %% @layout Animal 20 20
  %% @size Animal 160 80
  %% @route Animal Dog extension none solid 0 bottom:54 190,120 top:41
  Animal <|-- Dog
  style Animal fill:#ffeecc
```

Other Mermaid tools ignore the `%%` lines and show the same diagram without the manual layout. The grammar of each line is in [docs/design/contracts-ext.md](docs/design/contracts-ext.md).

## What it draws

| Class diagrams | Sequence diagrams |
| -------------- | ----------------- |
| Classes, fields, methods, generics, annotations, static and abstract members | Participants, actors, aliases |
| Inheritance, realization, composition, aggregation, association, dependency, lollipop interfaces | All 10 message arrow types |
| Multiplicities and labels | Activation bars |
| Colors from `style`, `classDef`, `cssClass` and `:::` | `loop`, `alt`/`else`, `opt`, `par`/`and`, `critical`/`option`, `break` |
| `direction TB`, `BT`, `LR`, `RL` | Notes (left of, right of, over) |

Not drawn: namespace frames, `autonumber`, `box`, `create`/`destroy`, `rect` colors, links and click events. Other diagram types are not supported.

## Command line

The same executable has a command line interface:

```sh
oxiuml diagram.mmd                      # open in the GUI
oxiuml check diagram.mmd                # report syntax errors (exit code 1 if any)
oxiuml render diagram.mmd -o out.pdf    # export PNG, JPG, SVG or PDF (by extension)
oxiuml parse diagram.mmd --pretty       # print the model as JSON
oxiuml layout diagram.mmd --write       # pin all boxes with @layout lines
```

Use `-` as the file name to read standard input. Global options: `--lang <en|ko>`, `--quiet`, `--version`, `--help`.

## License and credits

oxiuml is licensed under the GNU General Public License v3.0 or later. See [LICENSE](LICENSE).

oxiuml is a Rust rewrite of [easy-uml](https://github.com/ReuHomi/easy-uml), a team project. The rewrite makes the program lighter and removes most of its dependencies (Java, Node.js and the UMLet code base). It is a personal toy project, made for fun and to explore Rust. It has no relation to the easy-uml team or to any school.

- [easy-uml](https://github.com/ReuHomi/easy-uml): the original application and its diagram conventions.
- [UMLet](https://www.umlet.com/) (GPL-3.0): the drawing style of the diagram elements.
- [merman](https://crates.io/crates/merman-core) (MIT or Apache-2.0): Mermaid semantics in Rust.
- [Mermaid](https://mermaid.js.org/): the diagram language.
- [egui](https://github.com/emilk/egui), [tiny-skia](https://github.com/linebender/tiny-skia), [krilla](https://github.com/LaurenzV/krilla) and the other crates in `Cargo.lock`.

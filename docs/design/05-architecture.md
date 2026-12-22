# 05. Architecture

- Status: Approved for implementation (2026-11-29).
- Last updated: 2026-11-30.
- Language: ASD-STE100 (Simplified Technical English).
- Product name: `oxiuml` (decided 2026-11-30).
- Related documents: 00 (product), 01 (UI shell), 02 (rendering), 03 (interaction), 04 (pipeline), 06 (verification), 07 (roadmap).

## 1. Principles

1. The Mermaid source text is the single source of truth. The diagram is a function of the source text.
2. A canvas edit becomes a text edit. The application then draws the diagram again from the new text.
3. Each crate has one job. Dependencies go in one direction only.
4. Logic is pure where possible. The UI crate holds the only mutable application state.
5. Types prevent errors. Do not use a string or an integer where a domain type is possible.
6. The application does not copy defects or limits of the original program (00 §5).
7. Do not write Rust in the style of Java. Do not use class hierarchies, listeners, global maps, or nullable values (§7).

## 2. Workspace

```
oxiuml/                      (Cargo workspace)
├─ crates/
│  ├─ oxiuml-syntax          Mermaid text → typed model with source spans
│  ├─ oxiuml-sync            Layout directives in comments: read, and write as text edits
│  ├─ oxiuml-diagram         Elements, layout, apply, interaction, history (no I/O, no fonts)
│  ├─ oxiuml-render          Panel drawing rules, fonts, measurement, PNG/JPG/SVG/PDF export
│  └─ oxiuml                 Binary: command line interface and GUI (egui), i18n, files, settings
├─ docs/design/              Specifications (this folder)
├─ docs/design/ref/          Reference data made with the original program
└─ tests/ (in each crate)    Unit, golden, and property tests
```

Dependency direction (an arrow means "depends on"):

```
oxiuml ──▶ oxiuml-render ──▶ oxiuml-diagram ──▶ oxiuml-sync ──▶ oxiuml-syntax
   └──────────────────────────────▲──────────────────▲──────────────────▲
```

- `oxiuml-syntax` does not know about layout or drawing.
- `oxiuml-sync` knows the directive grammar (`@layout`, `@size`, `@font`, `@route`, `@style`, class `style`). It does not know about pixels on a screen.
- `oxiuml-diagram` defines the trait `TextMeasure`. It does not load fonts.
- `oxiuml-render` implements `TextMeasure` with real font files.
- `oxiuml` is the only crate that has I/O, threads, a window, and user-visible text.

## 3. Crate contents

### 3.1 `oxiuml-syntax`

- Public entry: `pub fn parse(source: &str) -> Parsed`.
- `Parsed` is `Result<Diagram, Vec<Diagnostic>>` plus the comment list. `Diagram` is `enum Diagram { Class(ClassDiagram), Sequence(SequenceDiagram) }`.
- The model has the same content as schema 1 of the original contract `model-json.md`. The `serde` feature makes the JSON form. The golden tests compare this JSON with the reference data.
- `Diagnostic` holds data, not text: `{ span, kind: DiagnosticKind, expected: Vec<TokenClass>, found: Option<TokenClass> }`. The `oxiuml` crate makes the English or Korean message.
- Source positions use the type `Span { start: Pos, end: Pos }`. `Pos` holds the line (1-based), the column, and the offset. The column and the offset count UTF-16 code units. The type `SourceText` is the only place that converts between UTF-16 offsets and byte offsets.
- Implementation: `merman-core =0.11.0` (features `diagram-class`, `diagram-sequence`) gives the Mermaid semantics. An own scanner gives the source spans. The phase 0 parser prototype became this crate in P1.

### 3.2 `oxiuml-sync`

- Reads directives: `pub fn read(comments: &[Comment]) -> Directives`.
- `Directives` is typed: `layout: BTreeMap<NodeName, Point<Doc>>`, `size: BTreeMap<NodeName, Size<Doc>>`, `font: BTreeMap<Target, FontSize>`, `route: BTreeMap<RelationId, Route>`, `style: BTreeMap<Target, Style>`.
- Writes directives: `pub fn write(source: &SourceText, parsed: &Parsed, changes: &[Change]) -> Vec<TextEdit>`.
- `Change` is an enum: `Moved`, `Resized`, `FontChanged`, `Restyled`, `Rerouted`, `RouteReset`, `Renamed`, `TextEdited`.
- The original contract `layout-comment.md` and the extension document `contracts-ext.md` define the grammar. The application reads the old forms. It writes the new forms where 00 §5 says so.

### 3.3 `oxiuml-diagram`

- Geometry newtypes: `Doc` (100 % zoom, `i32`), `Screen` (`f32`). `Point<S>`, `Rect<S>`, `Size<S>` carry the space as a type parameter. `View::to_screen` and `View::to_doc` are the only conversions.
- `enum ElementKind { Class, Generic, Frame, Note, Relation }`.
- `struct Panel` is the typed form of a UMLet panel. It has text lines and typed settings (`bg`, `fg`, `font_size`, `layer`, `group`, `line_type`, `m1`, `m2`). User text is always `Line::Text`. User text cannot become a setting.
- `Panel::to_umlet()` and `Panel::parse_umlet()` exist only for tests and reference comparison (feature `umlet-text`).
- `convert`: `pub fn layout(diagram: &Diagram, directives: &Directives, previous: Option<&Layout>, measure: &impl TextMeasure) -> Layout`. The rules come from the original design documents (04).
- `Layout` is a list of `Element { key: ElementKey, kind, bounds, panel, points }`. `ElementKey` is an enum: `Class(NodeName)`, `Relation(RelationId)`, `Participant(NodeName)`, `Lifeline(NodeName)`, `Message(StatementId)`, and so on.
- `interact`: a pure state machine. `fn handle(state: Gesture, event: PointerEvent, scene: &Scene) -> (Gesture, Vec<Effect>)`. `enum Gesture { Idle, Pressed, DragElements, Resize, DragRelationPoint, Lasso, Pan }`. Each variant holds only the data that it needs. Document 03 gives the rules (grid, 9 px stick distance, 5 px resize band).
- `history`: one history for each document. `enum Change { Code(TextEditGroup), Canvas(Command) }` (§5).

### 3.4 `oxiuml-render`

- `fn draw(element: &Element, theme: &Theme, fonts: &Fonts) -> DisplayList`. Document 02 gives the drawing rules.
- `DisplayList` is a list of `Shape` values (path, rectangle, ellipse, text run) in `Doc` coordinates. Each shape has a stroke, a fill, and a dash pattern.
- Back ends:
  - Screen: the `oxiuml` crate paints the `DisplayList` with the egui `Painter`.
  - PNG and JPG: `tiny-skia` and `image` (feature `raster`).
  - SVG: own writer, no extra crate (feature `svg`).
  - PDF: `krilla` (feature `pdf`).
- `Fonts` loads the operating system fonts. On Windows the order is Arial, then Malgun Gothic (P0 result, `ref/measure/`). Measurement uses unhinted advances. This gives the same widths as the original program.

### 3.5 `oxiuml` (binary)

- `main` reads the command line with `clap` (derive). Without a subcommand, it starts the GUI.
- Command line interface (§6) and GUI share one `Session` service layer. The command line does not start egui.
- `i18n` module: `enum Lang { En, Ko }`, default `En`. `enum Msg` lists all user-visible messages. Each variant can hold arguments. `fn text(&self, lang: Lang) -> Cow<'static, str>` uses an exhaustive `match`. A missing translation is a compile error. The settings file stores the language.
- Parse thread: one worker thread. Communication uses `std::sync::mpsc` channels. Each request has a `Generation` number. The UI applies a result only if its generation is the newest one.
- Single instance: the first process opens a local socket. A second process sends its file paths to the socket and stops.
- Crash recovery: copies of unsaved source in the settings folder. See [document 11](<11-crash-recovery.md>).
- Settings: TOML file in the operating system configuration folder (`directories`). Keys keep the original names where possible (`code_split_position`, recent files, window bounds, `lang`).

## 4. Data flow

1. The user types. The editor changes `Document.code`.
2. After 300 ms without input, the UI sends `(DocId, Generation, text)` to the parse thread.
3. The parse thread returns `Parsed`.
4. The UI calls `sync::read`, then `diagram::layout`, then `diagram::apply`. `apply` keeps manual state that has a key, and it reports lost canvas-only edits (#112, status line).
5. The UI paints the `DisplayList` of each element.
6. A canvas gesture gives `Effect` values. The UI turns them into `sync::Change` values. `sync::write` gives text edits. The UI applies the edits as one history group. Then step 2 starts again.

## 5. History (undo and redo)

- Each document has one history. Code edits and canvas edits go into the same history.
- A canvas edit on a generated element is a code edit, because it writes a directive. Undo restores the text. The diagram follows the text.
- A `Canvas(Command)` entry exists only for state that the text does not hold.
- A new drawing does not clear the history.
- The editor groups typing in the same way as the original program (01 §4).

## 6. Command line interface

```
oxiuml [FILES]...                         Open the GUI. Open FILES as tabs.
oxiuml check <FILE>                       Parse. Print diagnostics. Exit code 0 or 1.
oxiuml parse <FILE> [--pretty]            Print the model as JSON (schema 1).
oxiuml render <FILE> -o <OUT> [--scale N] Export. The extension of OUT selects PNG, JPG, SVG, or PDF.
oxiuml layout <FILE> [--write]            Print the element list. With --write, add @layout for all boxes.
Global options: --lang <en|ko>, --quiet, --version, --help
```

- `-` as FILE reads standard input. `-o -` writes to standard output (SVG and JSON only).
- Diagnostics go to standard error in the form `FILE:LINE:COLUMN: message`.
- Exit codes: 0 success, 1 diagnostics, 2 usage error, 3 I/O error.

## 7. Rust practice

| Do | Do not |
| --- | --- |
| Use an `enum` for a closed set (element kinds, gestures, changes, messages) and use exhaustive `match`. | Do not use a trait object for a closed set. |
| Use a trait only at a real boundary (`TextMeasure`, export back ends). | Do not make a trait that has one implementation. |
| Use newtypes for units and identifiers (`Doc`, `Screen`, `Utf16Offset`, `NodeName`, `RelationId`). | Do not pass bare `i32`, `usize`, or `String` across crate boundaries for these values. |
| Use `Option` and `Result`. Use `thiserror` in library crates and `anyhow` only in the binary. | Do not use `unwrap` or `expect` in library code, except in tests. Do not panic for user input. |
| Use owned data in the document. Refer to elements with keys or indices. | Do not use `Rc<RefCell<_>>` graphs, global state, or callbacks for data flow. |
| Use iterators and `checked_`/`saturating_` arithmetic for sizes. | Do not use unchecked integer arithmetic on user values (#105 B8). |
| Mark pure functions with `#[must_use]` where a caller can forget the result. | |
| Use `#![forbid(unsafe_code)]` in every library crate. The `oxiuml` binary uses `deny` and allows one function: the Windows `AttachConsole` call in `console.rs`. | |

Workspace lints: `clippy::all` and `clippy::pedantic` at warn level, `unsafe_code` forbidden, `missing_docs` at warn level for public items of the library crates. CI runs `cargo fmt --check`, `cargo clippy -D warnings`, and `cargo test` on Windows, macOS, and Linux.

## 8. Dependencies

| Crate | Use | Where |
| --- | --- | --- |
| merman-core =0.11.0 | Mermaid semantics | oxiuml-syntax |
| serde, serde_json | Model JSON, settings | syntax (feature), oxiuml |
| thiserror | Library errors | library crates |
| tiny-skia, image (png, jpeg) | Raster export | render (feature `raster`) |
| krilla | PDF export | render (feature `pdf`) |
| winresource | Windows executable resources | oxiuml (build dependency) |
| windows-sys | AttachConsole for CLI output | oxiuml (Windows only) |
| ab_glyph | Glyph outlines and advances | render |
| eframe / egui 0.37 (glow) | GUI | oxiuml (feature `gui`, default) |
| rfd | Native file dialogs | oxiuml |
| clap (derive) | Command line | oxiuml |
| directories, toml | Settings | oxiuml |
| anyhow | Binary errors | oxiuml |
| quick-xml | Read reference `.uxf` files | dev-dependency only |
| proptest | Property tests (round trips) | dev-dependency only |
| criterion | Benchmarks | dev-dependency only |

Add a dependency only when a phase needs it. Write the reason in the pull request.

## 9. Decisions

| Item | Decision |
| --- | --- |
| File dialogs | Native dialogs (rfd). |
| Canvas-only edits lost on redraw (#112) | Show a status line message. |
| UMLet legacy menus (Generate, Mail, Print, Options, BMP, EPS, GIF) | Removed. |
| Export formats | PNG, JPG, SVG, PDF. |
| `.uxf` | Not an application feature. Tests read reference `.uxf` files. |
| UI shell style | Standard Rust application style (egui). The layout, menu items, and shortcuts follow the original. The diagram drawing is the same as the original. |
| Single instance | A second start opens its files as tabs in the first window. |
| UI language | English and Korean. Default English. Setting in the settings file and in the GUI. |
| Documentation and pull requests | English. Specifications use ASD-STE100. |
| Product name | `oxiuml` (decided 2026-11-30). |

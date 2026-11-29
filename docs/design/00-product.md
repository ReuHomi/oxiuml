# 00. Product definition and equivalence criteria

- Status: Draft (for review).
- Original baseline: `ReuHomi/easy-uml` at `main` commit `5a3f233` (2026-11-28), slides v4 and script v3 (presentation: 2026-11-30).
- Product name: Not decided. This document uses the work name **oxiuml**.
- The [architecture](<05-architecture.md>) takes precedence if the specifications disagree.

## 1. Product definition

The application replaces the original with one Rust executable. It has the same purpose as the original in the presentation:

> Draw UML diagrams from code. Adjust the diagrams on the canvas. Professor Choi Dong-bin uses the diagrams in research papers.

- Mermaid lets the user write a complete diagram quickly. The user cannot move its elements by hand. One line edit can change the full layout.
- UMLet lets the user edit elements by hand. The user must create each element separately.
- The application puts the code editor on the left and the canvas on the right. The application draws the diagram from the code. A canvas edit adds or changes a line in the code.

### Two requirements with the highest priority

1. **An attached line end moves with its node.** When the user drags a box, the attached line ends follow it.
2. **The diagram is the same after the user opens it again.** One `.mmd` file stores positions, sizes, colors, font sizes, and permitted line bends.

## 2. Requirements R1–R20

All original requirements apply.

| ID | Requirement | Evidence in the original | Check in the new application |
| --- | --- | --- | --- |
| R1 | Class and sequence diagrams | Integration tests | 11 example pairs and 76 official examples |
| R2 | Line ends attach to nodes (highest priority). | Line-end attachment tests | Attachment table in [interaction](<03-interaction.md>) and replay tests for the same operations |
| R3 | Code editor and canvas in one window | Screen without the removed panels | Compare the [UI shell](<01-ui-shell.md>) with the reference captures. |
| R4 | Code defines the full diagram. The canvas changes details. | Integration tests | Pipeline tests |
| R5 | Edits in each view update the other view. | Tests for canvas edits that change the code | Port the sync tests. |
| R6 | Mermaid compatibility | 76 official examples | Use the same examples. |
| R7 | Complete code editor, with error positions and Korean messages | `ErrorText` tests | Use the same Korean text. |
| R8 | No other diagram languages | Scope decision | Check the same scope. |
| R9 | Direct keyboard input, with the Korean IME | Scope decision | Do a manual check on Windows and macOS. |
| R10 | Node position change → `%% @layout` | | Sync tests |
| R11 | Node size change → `%% @size` | | Sync tests |
| R12 | Font size 10–32, with no broken output → `%% @font` | | Size calculation tests |
| R13 | Line path or bend → `%% @route` | | Sync tests |
| R14 | Black and white | | Compare the default colors with the original. |
| R15 | At least 4 colors (class `style` or `%% @style` as applicable; sequence `%% @style`) | | Sync tests |
| R16 | The user can continue to edit after a save. | | Save and reopen tests |
| R17 | The diagram is identical after a reopen (sequence message bends are not applicable). | | Save and reopen tests |
| R18 | PNG and JPG export | | Export tests and reference image comparisons |
| R19 | No internet access is necessary. | ZIP with Java and Node (measured: 143 MB) | One executable and no network access |
| R20 | Standard Windows shortcuts, with Cmd on macOS | | Shortcut table tests and manual checks |

## 3. Equivalence criteria (user decision, 2026-11-28)

- The diagram design and the core functions match the original.
- The window layout, retained menus, and Korean messages follow the original. The element shapes and canvas controls also follow the original.
- Dimensions, coordinates, and interaction rules match exactly. These rules include the attachment distance, the grid, line-end movement, and resize operations.
- Permit only pixel differences due to font rasterization. The renderer does not use Java2D. Antialiasing and glyph rasterization thus differ.
- Both programs open the same `.mmd` file with the same diagram coordinates and sizes, subject to the fixes in Section 5.
- Use applicable Rust libraries or source code only if they can give the required result.

### Additional principles (user decision, evening of 2026-11-28)

- Do not copy the original defects or limits. Correct them where possible. Section 5 gives the fixes. Match what the original is intended to do.
- Remove legacy UMLet functions when possible. Do not include Generate, Mail, Print, Options, or BMP, EPS, and GIF export. The menu bar does not need the Mail button.
- Use Rust types to prevent errors. Use newtypes for coordinate spaces, enums for states, and typed `Panel` settings. See [Architecture §7](<05-architecture.md#7-rust-practice>).
- Select a name that suits a standard Rust application. Candidate names are under review.

## 4. Scope

### Included

- Parse Mermaid class and sequence diagrams. Show diagnostics in English or Korean. Keep the last valid diagram on error. Wait 0.3 seconds after input stops before the next parse.
- Draw class and sequence diagrams. See [Rendering](<02-rendering.md>).
- Support selection, moves, arrow keys, resize, line ends, permitted bends, attachment, and group moves. Also support zoom, pan, color, font size, and automatic line paths. See [Interaction](<03-interaction.md>).
- Write `@layout`, `@size`, `@font`, `@route`, `@style`, and class `style`. Fix the positions in the source at save time.
- Follow the `.mmd` file rules. Retain tabs, recent files, close warnings, and the code editor width.
- Export **PNG, JPG, SVG, and PDF**. SVG and PDF use the same list of shapes. The user adds these two formats after the original presentation scope.
- Use native file dialogs.
- Keep shortcuts and the macOS edit keys.
- Accept `.mmd` files through drag and drop.

### Excluded

- Other diagram languages and diagram types other than class and sequence (R8).
- UMLet element and property panels. The customer confirms their removal (#58).
- Legacy UMLet menus: Generate, Mail (and its menu-bar button), Print, and Options. Do not export BMP, EPS, or GIF.
- Custom elements that compile Java code.
- The Node bridge.

### Decision record (2026-11-28)

| Item | Decision |
| --- | --- |
| Name | The final name is not decided. The work name is **oxiuml** (oxide + UML). Replace the work name in all crates and configuration references when the final name is available. |
| UI shell style | Use the standard egui look. Keep the code editor on the left, the canvas on the right, the tabs, and the status line. Keep the applicable menu items, shortcuts, and Korean text. Match the original diagram appearance on the canvas. |
| `.uxf` | Do not include it as an application feature. It is a UMLet XML format for UMLet, Umletino, and the UMLet VS Code extension. Save the diagram in one `.mmd` file. Only tests read reference `.uxf` files. |
| File open when the application is open | Open the files in tabs in the existing window, as in the original. |
| UI language | Use English by default. Let the user select English or Korean in the UI or the settings file. |

## 5. Limits and defects of the original and their fixes

| Original limit or defect | Fix | Existing `.mmd` compatibility |
| --- | --- | --- |
| A sequence note or frame uses a statement index for its color (for example, `note:3`). An inserted statement can change the target. | Put `%% @style fill:#ffeeaa` on the line immediately above the target statement. With no target in the comment, the directive applies to the next statement. Move the comment with the statement. Write the new form and read both forms. | Read the old form. |
| A change to the relation type or direction breaks the `@route` link. | Check for a removed relation ID and exactly one new ID between the same two classes in one code edit. Move the route to the new ID. | No change. |
| A class or participant rename breaks links from `@layout`, `@size`, `@font`, `@route`, and `style`. | In one code edit, detect a name change at the same declaration range. Update the relevant names in directives and style statements. | No change. |
| The user cannot edit text on the canvas. | Open an input field for names and members when the user double-clicks a box. Write the edit at the applicable source range. | No change. |
| The original does not save sequence message bends. | Keep sequence messages horizontal, as UML specifies. Do not permit a bend operation on a sequence message. | No change. |
| The source does not immediately record positions from arrow keys or canvas undo. | Record each completed position change in `@layout`. This includes mouse moves, arrow keys, and undo. | No change. |
| The original does not save relation font sizes and colors in `.mmd` files. | Write `%% @font` and `%% @style` with the 6-field relation ID. | The original ignores the new lines. |
| Mermaid `style` cannot set colors on class names with Korean characters or dots (#111). | Write `%% @style <name> fill:…` for these classes. | The original ignores the new lines. |
| A note in a namespace disappears without a notice (#111). | Count the statements that the application does not draw. Show `그리지 않은 문장 N개` in Korean on the status line. | — |
| A redraw from code clears the canvas undo history (#51). | Use one history per document. Record canvas edits and code edits in the same history. See [Architecture §5](<05-architecture.md#5-history-undo-and-redo>). | — |
| Redraw discards canvas-only edits without a notice (#112). | Show a message on the status line. The other fixes prevent most edits that the source cannot store. | — |
| A global map keeps discarded elements (#122). | The document owns its elements. Do not use global state. | — |
| The canvas shows off-grid coordinates as if they were on the grid (#132). | Draw elements at the model coordinates. | — |
| A center-connected message causes a null pointer exception and a `null` error (#137). | Skip only that message and show a notice. | — |
| The renderer reads user text as UMLet settings (#105 B7). | Use typed `Panel` settings. User text cannot become a setting. See [Architecture §3.3](<05-architecture.md#33-oxiuml-diagram>). | — |
| The space between existing sequence participants is too small for a new long message (#66). | Calculate the space again for participants without fixed positions. Show a status line message if the space between fixed participants is too small. | — |
| The original gives no notice for an input above the 10000 px size limit (#131). | Show a status line message and draw at the size limit. | — |
| The editor changes before the save check when fixed positions increase the file size above 5 MiB. | Calculate the source with the fixed positions first. Check its size before you apply the edits. | — |

## 6. Design documents

| Document | Content | Owner | Status |
| --- | --- | --- | --- |
| [00: Product](<00-product.md>) | This document | Lead | Draft |
| [01: UI shell](<01-ui-shell.md>) | Window, split, tabs, menus, status text, dialogs, and settings | Terra extracts; lead reviews | Draft (5 items: TO VERIFY) |
| [02: Rendering](<02-rendering.md>) | 5 element types, arrowheads, text, selection marks, zoom, and export dimensions | Sol extracts; lead reviews | Draft (5 items: TO VERIFY) |
| [03: Interaction](<03-interaction.md>) | State machine for selection, drag, attachment, resize, line edits, keys, menus, and source updates | Luna extracts; lead reviews | Draft (3 items: TO VERIFY) |
| [04: Pipeline](<04-pipeline.md>) | Parse, conversion, and sync; map the original [contracts](<../../_ref/easy-uml/docs/contracts/>) and design rules to Rust components | Lead | Draft |
| [05: Architecture](<05-architecture.md>) | Crates, modules, model, threads, undo, and files | Lead | Approved (4 decision items in the Korean draft) |
| [06: Verification](<06-verification.md>) | Reference data, comparison methods, and the Java test port table | Lead | Draft |
| [07: Roadmap](<07-roadmap.md>) | Phases, acceptance criteria, and agent assignments | Lead | Draft |
| [Reference data](<ref/>) | 12 PNG and UXF pairs from the original and 76 parse result pairs | Terra | Complete, except for screen captures. Capture the screen manually. |

Start implementation after the design review. Do not use the phase 0 spikes as design specifications. These include `spikes/shell` and the parser prototype in `crates/eu-core`.

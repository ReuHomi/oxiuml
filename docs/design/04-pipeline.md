# 04. Parse, layout, and source update pipeline

- Status: Draft (for review).
- Follow the original contracts and design rules where they agree with [Architecture](<05-architecture.md>) and [Product §5](<00-product.md#5-limits-and-defects-of-the-original-and-their-fixes>). This document maps those rules to the Rust crates. Use the [directive extensions](<contracts-ext.md>) with the original comment contract.

| Original reference | Content |
| --- | --- |
| [Model JSON](<../../_ref/easy-uml/docs/contracts/model-json.md>) and [11 example pairs](<../../_ref/easy-uml/docs/contracts/examples/>) | Parser output, schema 1 |
| [ID rules](<../../_ref/easy-uml/docs/contracts/id-rule.md>) | Class, participant, and relation IDs |
| [Layout comments](<../../_ref/easy-uml/docs/contracts/layout-comment.md>) | `@layout`, `@size`, `@font`, `@route`, `@style`, and class `style` source updates |
| [Parser invocation](<../../_ref/easy-uml/docs/contracts/parser-invocation.md>) | 300 ms delay, newest result only, and error display |
| [Class design](<../../_ref/easy-uml/docs/class/design.md>) | Class panel content, box dimensions, layout, and relations |
| [Sequence design](<../../_ref/easy-uml/docs/sequence/design.md>) | Sequence panel content, dimensions, layout, messages, and the coordinate table in §11 |
| [Sync notes](<../../_ref/easy-uml/docs/sync/>) (`*.md`) | Directive read and write rules |

## 1. Data flow

```text
Source ──(300 ms without input)──▶ parse ──▶ Model (schema 1)
                                              │
                              sync::read ◀────┤  comments → directives
                                              ▼
                   layout(model, directives, previous, measure)
                                              ▼
                                   Layout (list of Element)
                                              ▼
                     apply: match canvas elements by key (one UI state)
                                              ▼
                                      draw and paint (02)

Canvas edit (release, size, color, font, path) ──▶ sync::write ──▶ source edits
```

Apply the text edits as one history group. Then start the same parse flow. See [Rendering](<02-rendering.md>) and [Interaction](<03-interaction.md>).

## 2. Intermediate representation

The original converter returns `ElementSpec { key, id, bounds, panelAttributes, additionalAttributes }`. See the original [class design §2](<../../_ref/easy-uml/docs/class/design.md>). The Rust model uses typed fields:

| Field | Rust form | Reference form |
| --- | --- | --- |
| Key | `ElementKey` | For example, `class:Animal`, `relation:0`, `participant:A`, `message:4` |
| Element kind | `ElementKind` | `Class`, `Generic`, `Frame`, `Note`, `Relation` |
| Bounds | `Rect<Doc>` | Absolute logical px at 100% zoom; use `i32`. |
| Panel | `Panel` | UMLet text, for example `*Animal*\n--\n+String name` |
| Points | Relation geometry in `Element` | `additional_attributes`: pairs of `f64` values relative to the top left of the reference bounds |

1. Port the expected strings and coordinates from the original converter tests. Include the original sequence coordinate table (§11).
2. Draw the typed `Panel` using the [drawing rules](<02-rendering.md>). Preserve the effects of `*…*`, `--`, `bg=`, `fg=`, `fontsize=`, `lt=`, `m1=`, `m2=`, `layer=`, and `group=`.
3. Compare the four reference values (kind, bounds, panel text, and points) from [reference data](<ref/>) (`*.uxf`). The application does not open or save `.uxf` files.

Use `Panel::to_umlet()` and `Panel::parse_umlet()` only in tests with the `umlet-text` feature. User text always uses `Line::Text`. It cannot become a setting (#105 B7). Apply the original escape rules when tests serialize the reference panel text. See the original [class §4](<../../_ref/easy-uml/docs/class/design.md>) and [sequence §5](<../../_ref/easy-uml/docs/sequence/design.md>).

In tests, read the panel forms that the converter makes and the common forms for the 5 reference element types. Keep other UMLet facets as reference text only. The renderer draws typed data and does not parse UMLet panel text.

## 3. Crate responsibilities

### Parse (`oxiuml-syntax`)

- Parse source into the typed model. Use `serde` to produce the schema 1 JSON. Lines start at 1. Columns start at 0. Columns and offsets use UTF-16 code units. The end of a span is exclusive.
- Use `merman-core =0.11.0` (MIT/Apache) for syntax and semantics. Use a separate scanner for source spans. The original uses the official Mermaid database and adds span records to jison (presentation page 15).
- P0 matches the 11 example pairs exactly, including Korean diagnostic text for cases 08 and 09. The prototype accepts all 76 official examples.
- **TO VERIFY:** Compare all output for the 76 official examples against the original Node bridge. P0 checks acceptance only. List the differences between merman's Mermaid 12.3 and the original Mermaid 12.0.0.
- The Korean draft proposes a class and sequence subset parser if that comparison fails. The approved architecture selects `merman-core`; use its lexer only as a reference if that choice changes.
- Port the original preparation rules and tests. Remove front matter, preserve entities, keep PUA markers, and extract `%%` comments. See the original [`prep.mjs`](<../../_ref/easy-uml/mermaid-bridge/src/prep.mjs>), [`comments.mjs`](<../../_ref/easy-uml/mermaid-bridge/src/comments.mjs>), and [`range.mjs`](<../../_ref/easy-uml/mermaid-bridge/src/range.mjs>).
- Return diagnostic data, not UI text. Use the Korean wording from the original `ErrorText` tests in `oxiuml`. See the [UI text table](<01-ui-shell.md>).

### Class layout (`oxiuml-diagram`)

- Follow the original [class design §§4–10](<../../_ref/easy-uml/docs/class/design.md>). The original flow is `ClassTextBuilder` → `BoxSizer` → `ClassLayouter` → `RelationRouter`.
- Use the original code and tests for manual sizes, font sizes, and routes when older original design text differs. In Rust, pass these values in `Directives`, with fixed positions. Pass the previous layout and text measurer separately.
- Limit the size to 10000 px and prevent integer overflow (#105 B8). Report inputs above the size limit on the status line (#131).

### Sequence layout (`oxiuml-diagram`)

- Follow the original [sequence design §§4–9](<../../_ref/easy-uml/docs/sequence/design.md>). Use the §11 coordinate table as the first golden test.
- The original converter takes 7 arguments, including style input. The Rust entry takes styles in `Directives`. Preserve the `seq-<name>` group rule and the −1/1 layer values. Read applicable styles from the original and extension contracts.
- For a center-connected message without `to`, report that message as skipped (#137). Draw the other statements. The original throws a null pointer exception and keeps the last diagram. Do not copy that defect.

### Measure text (`oxiuml-diagram` and `oxiuml-render`)

- The original `FontTextMeasurer` uses `SansSerif` at 14 pt. It scales measurements for `fontsize=`. Differences near a boundary can change a box size after 10 px grid rounding.
- Implement `TextMeasure` in `oxiuml-render`. Use the physical fonts from the original JRE baseline. P0 identifies Arial, then Malgun Gothic, on Windows. See [measurements](<ref/measure/>) and [Rendering](<02-rendering.md>).
- **TO VERIFY:** Check physical font maps on the remaining systems. Use the reference captures to check glyph fallback.
- Use the same test text measurers, for example 10 px per character and 20 px for line height.

### Read and write directives (`oxiuml-sync`)

Port the pure functions from `com.easyuml.sync`. They convert text to values or supply text edits.

| Original class | Function | Original test |
| --- | --- | --- |
| `LayoutComments` | Read and write `@layout`. | `LayoutCommentsTest` |
| `CanvasMoves` | Get names from keys. Convert screen coordinates to 100% coordinates. Record positions for multiple boxes. | `CanvasMovesTest` |
| `BoxComments`, `BoxLook` | Read and write `@size` and `@font`. | `BoxCommentsTest` |
| `ClassStyles`, `ClassColors` | Update class `style`. | `ClassStylesTest`, `ClassStylesBridgeTest` |
| `SequenceStyles` | Read and write `@style`. | `SequenceStylesTest`, `SequenceStylesBridgeTest` |
| `CanvasStyles` | Find and write style changes as one group. Report changes that have no source form. | `CanvasStylesTest` |
| `RelationIds`, `RouteComments` | Identify relations and update `@route`. | `RouteCommentsTest` |
| `DiagramDeclaration`, `CommentSpace` | Find the declaration line and apply comment whitespace rules. | `DiagramDeclarationTest`, `CommentSpaceTest`, `InlineDeclarationBridgeTest`, `UnicodeIndentBridgeTest` |

- Use UTF-16 offsets for source positions. Convert to byte offsets in `SourceText` immediately before a Rust string edit.
- Return `Vec<TextEdit>` with the range and replacement text in each edit. Apply the list as one undo group. Preserve the cursor position by the original rules.

### Apply a layout (`oxiuml-diagram`)

- Replace generated elements by key. Preserve manual state where the key permits it. Do not import manual elements from `.uxf`.
- Supply the current layout as `previous` for the next conversion. Include class positions and widths, and participant head positions. Apply origin and zoom conversions.
- Give a new or changed fixed-position directive priority over the current position. An unchanged directive does not discard a later canvas movement.
- Do not treat view pan or zoom as an element edit. A command that changes document coordinates writes the new positions.
- Keep the font size and foreground for the same relation ID on redraw (#63, #65). Use the extension directives for persistent source values.
- At save time, calculate edits that record positions, styles, and paths (`pinBoxPositions`, `stylesToPin`, `routesToPin`). Do not redraw for this operation.
- For whitespace-only code, remove generated elements only.

| Original defect | Fix |
| --- | --- |
| #112 C2: A redraw silently discards canvas-only edits. | Show a status line message. Do not use an overlay to retain the edits. |
| #122: A global map keeps discarded elements. | The document owns its elements. Do not use a global map. |
| #132: The canvas shows off-grid coordinates on the grid. | Draw the model coordinates. Keep the original grid snap during a drag. |
| #51: A redraw clears canvas undo history. | Use one history for each document. Do not clear it on redraw. |

## 4. Parse requests

- Wait 300 ms after the last input. Send the request to one worker thread. Apply only the result for the newest generation.
- On a parse error, show the diagnostic on the status line. Keep the last valid diagram.
- Parse in the same process. Do not use the original process start limit of 15 seconds or the request limit of 3 seconds. Do not restart a Node process. Run large inputs on the worker thread so the UI can continue.

## 5. File format

- Follow the original `MermaidFiles` rules for `.mmd`. Write UTF-8 with no BOM and use LF. On read, remove the BOM and normalize CRLF and CR to LF. Apply a 5 MiB limit to input bytes before normalization for GUI files and CLI files or standard input. Use the same limit when writing Mermaid source. Write a temporary file in the same folder, then replace the target. Check the source size with fixed positions before you change the editor.
- Use `.uxf` only to read reference fixtures. Use the original `DiagramFileHandler` rules to read `zoom_level` and interpret the saved coordinates. See [Rendering](<02-rendering.md>) for the difference between zoom coordinates and logical coordinates.

## 6. Decisions and checks

| Item | Decision |
| --- | --- |
| #105 B7: Protection of user text | Use the typed `Panel` in Section 2. |
| #111: Color on a class with a Korean name | Write `%% @style <name> fill:…`. See [Product §5](<00-product.md#5-limits-and-defects-of-the-original-and-their-fixes>). |
| New attached `@style`, relation `@font`, and relation `@style` | Use [the extension contract](<contracts-ext.md>). Read original forms without conflict. |
| Measurement font | Use the P0 results for the original Windows JRE. Other systems: TO VERIFY. |

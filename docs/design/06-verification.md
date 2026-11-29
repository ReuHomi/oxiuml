# 06. Verification

- Status: Draft (for review).
- Use tests to verify a match with the original program. Use manual checks for the IME, the feel of canvas controls, and the operating system UI.

## 1. Reference data

The [reference data](<ref/>) comes from the original `main` commit `5a3f233`.

| Data | Count | Source |
| --- | --- | --- |
| `*.png` | 12 | Run the original pipeline without a window: `NodeMermaidParser` → converter → `DiagramApplier` → `ImageExport`. |
| `*.uxf` | 12 | Save UMLet data in the same run. The data contains the original element kinds, bounds, panel text, and point lists. |
| `parse/*.mmd`, `parse/*.json` | 76 pairs | Parse the official examples with the original Node bridge. |
| Screen captures | 0 | The automatic capture fails. See the manual capture list in Section 5. |

See the [reference instructions](<ref/README.md>) to make the data again. If the original `main` baseline changes, make new reference data and review the differences.

## 2. Checks at each layer

| Layer | Input and comparison | Acceptance criteria |
| --- | --- | --- |
| Parse | 11 example pairs and 76 official examples → `examples/*.json` and `ref/parse/*.json` | Compare all JSON values. Each difference must have an entry and a reason on the list of permitted differences. |
| Text measurement | Text widths from the original JRE (200 strings × font sizes 10–32) → Rust measurements | The difference is at most 0.01 px. Box sizes match exactly after rounding up to 10 px. |
| Layout | 12 inputs → element lists from `ref/*.uxf` | The kind, position, size, panel text, and points match. Convert the typed `Panel` to reference panel text for this test. |
| Layout unit tests | Expected values from the original Java converter tests | The ported tests pass. Include the coordinate table in original sequence design §11. |
| Draw | Load `ref/*.uxf` in tests and render PNGs → `ref/*.png` | Image sizes match exactly. Mask the text areas. At least 99.5% of line and shape pixels match. The ink bounds in text areas are within ±1 px. |
| Source updates | Inputs and expected text from 13 sync tests and 4 pipeline tests | The source matches the expected bytes, except where an approved fix changes the result. |
| Interaction | Replay events from `UmletStickingTest`, UMLet `StickablesTest`, `RelationRoutesToCodeTest`, and `CanvasStylesToCodeTest` in `oxiuml-diagram` | Coordinates, point lists, and code match the expected results, with the approved fixes. |
| Application | 15 original app tests (see [UI shell](<01-ui-shell.md>)): save and reopen, close warnings, export, split position, and other cases | Replay the applicable scenarios in `oxiuml` and its library crates. The tests pass. |

Verify layout and drawing independently with the `.uxf` reference fixtures. If both checks pass, the pipeline reproduces the original drawing for the reference cases.

## 3. Port the original Java tests

The original Java tests are in [the `com.easyuml` test directory](<../../_ref/easy-uml/umlet-standalone/src/test/java/com/easyuml/>).

| Original group | Rust test location | Notes |
| --- | --- | --- |
| `parser/*Test`, `mermaid-bridge/test/*.test.mjs` | `crates/oxiuml-syntax/tests/parse_*.rs` | Include source positions, Unicode, and PUA cases from the Node tests. |
| `classdiagram/*Test` | `crates/oxiuml-diagram/tests/convert_class_*.rs` | Use the same test text measurer. |
| `sequence/*Test` | `crates/oxiuml-diagram/tests/convert_sequence_*.rs` | Use the same test text measurer. |
| `sync/*Test` | `crates/oxiuml-sync/tests/sync_*.rs` | Make table-driven tests. |
| `parser/integration/*Test` | `crates/oxiuml/tests/pipeline_*.rs` | Run parse, layout, source directives, and reopen steps. |
| `app/*Test` | `crates/oxiuml/tests/app_*.rs` and the applicable library tests | Port only the scenarios from tests that depend on Swing. |

Put the original test name in a comment at the Rust test. This identifies the source of each port.

## 4. Performance criteria

| Item | Original | Target |
| --- | --- | --- |
| Distribution size | 143 MB ZIP (measured) | One executable, at most 15 MB |
| Start to first screen | No measurement (JVM and Node) | At most 500 ms |
| Parse and draw 50 classes | Within 3 seconds (original test criterion) | At most 100 ms |
| Display during a drag | | 60 fps with 500 elements |

## 5. Manual checks (last phase)

- Repeat the original presentation demonstrations 1 and 2 in order. Do this on Windows and macOS.
- Check Korean IME text under composition, candidate-window position, the 300 ms delay during composition, and the cursor.
- Open the same `.mmd` file in both applications. Put both windows side by side. Compare captures of startup, each menu, selection, attachment outlines, and lasso. Also compare 150% zoom, file dialogs, and close warnings. Use the standard egui shell and native dialog decisions when you compare the captures.
- Capture the original application on the user's computer. The automatic capture does not work.
- The review list has 13 TO VERIFY items across [01](<01-ui-shell.md>), [02](<02-rendering.md>), and [03](<03-interaction.md>). Use the captures for these checks.

# 09. Code audit fixes (2026-12)

- Status: Merged (2026-12-10, PR #9). The manual check on a real machine is open.
- Source: read-only code audit (Sol, 2026-12-10), checked by the lead. Each runtime defect has a reproduction test. CI showed that each of these tests failed before the fix, on Windows, macOS, and Linux.
- Language: ASD-STE100 rules apply to this document.
- The [architecture](<05-architecture.md>), [pipeline](<04-pipeline.md>), and [directive extensions](<contracts-ext.md>) take precedence if this document disagrees with them.

## 1. Purpose

The audit found 17 items (OX-01 to OX-17). This document gives the fix and the tests for the 11 items that change behavior or the build. The other 6 items are about performance and fuzz testing. They need measurement first. Section 4 lists them.

## 2. Process

1. Each runtime item (OX-01, 02, 03, 05, 06, 09, 12, 13) got a test that fails on the old code. CI ran these tests before the runtime fixes. OX-14, 15 and 16 change CI, packaging and the lock file, so they have no such test.
2. Four agents (Sol 6.2) wrote the fixes in four branches. Each branch had its own files.
3. The lead merged the branches and made CI pass.
4. A review found that OX-01 still failed when two identical statements or relations were swapped. Commit 6f6c934 added the style directive check and two regression tests.

## 3. Defects and fixes

### OX-01. A canvas edit on a stale canvas can change a different statement

**Severity:** High.

**Symptom:** The canvas shows `First` and `Second`. The user adds `New` above them in the code. Before the canvas redraws, the user changes the color of `First`. The color goes to `New`. The same defect applies to a duplicate relation ordinal.

**Cause:** Fix D1 (document 08) parses the current code when the stored parse is stale. But the canvas keys come from the old parse. A message key is a position in the statement list. After an insert, the same position is a different statement.

**Fix:** New module `app/document/targets.rs`. When the stored parse is stale, `writeback` checks each change:

- A class or participant name must exist in the old parse and in the current parse.
- A statement index or a relation ordinal is used only if the full ordered list is the same in the two parses. Source spans are ignored.
- Attached and keyed style directives must also match for positional targets. Successful canvas style writebacks update the directive baseline without waiting for a redraw.

If a check fails, the source does not change. The edit stays canvas-only, and the writeback notice shows. Consecutive edits that do not change the list (D1) still go into the source.

**Tests:** `ox01_style_edit_after_insert_does_not_style_new_message`, `ox01_style_edit_after_insert_does_not_style_new_duplicate_relation`.

### OX-02. Save overwrites a change that another program made

**Severity:** High.

**Symptom:** The user opens a file. Another editor saves the same file. The user saves in oxiuml. The other change is lost without a warning. Also, Save As can select a file that is open in a different tab.

**Fix:**

- Opening and saving keep a digest of the raw file bytes (`DiskSnapshot`).
- Before a normal save replaces the file, the save compares the digest with the disk. If they are different, the save stops with `SaveError::ModifiedExternally`.
- A dialog gives four choices: Reload from disk, Save as, Overwrite, and Cancel.
- Save As stops with `SaveError::OpenInAnotherTab` if a different tab has the target file. The check uses the same path identity as Open.

**Limits:** The check and the replacement are not one atomic operation. Hard-link aliases are not detected. A change of only the line endings counts as a change.

**Tests:** `ox02_save_does_not_overwrite_external_change`, `ox02_saves_unchanged_file_and_refreshes_snapshot_after_overwrite`, `ox02_save_as_rejects_target_in_another_tab`.

### OX-03. Directive text in YAML front matter is read and written

**Severity:** Medium.

**Symptom:** A YAML value that contains `%% @layout A 900 100` moves box A. When the user moves A, the application changes the YAML text.

**Fix:** `oxiuml_syntax::directive_line_indices` gives the lines that can contain a directive. It excludes YAML front matter and `%%{ … }%%` initialization blocks. The parser, the reader, the writer, and the editor tracking use this one function. New directives go after the front matter.

**Tests:** `ox03_layout_text_in_front_matter_is_not_a_directive`, `ox03_moving_a_class_preserves_front_matter`, `ox03_initialization_block_is_not_a_directive_or_an_insertion_anchor`.

### OX-05. Large coordinates put relation points outside their bounds

**Severity:** Medium.

**Symptom:** `@layout A -2000000000 20` and `@layout B 2000000000 20` are valid `i32` values. The relation between A and B gets points outside its bounds. The canvas then cuts the line.

**Fix:** The route and bounds conversion use wide, checked arithmetic before the values become `i32`. If a relation cannot fit, the layout skips it and reports `GeometryOutOfRange`. The skipped count in the GUI includes it. Box positions do not change.

**Test:** `ox05_extreme_class_positions_keep_relation_points_within_bounds_or_skip`.

### OX-06. "Default" color shows an inherited `classDef` color

**Severity:** Medium.

**Symptom:** `class A:::warm`, `classDef warm fill:red`, and `style A fill:blue`. The user sets Background to Default. The application removes the blue, and red shows after the redraw.

**Fix:** The commit and the save-time pin use one color resolver. A reset goes into the source only if no inherited color shows after the reset. Otherwise the reset stays canvas-only, as in D3 (document 08).

**Test:** `ox06_reset_with_classdef_fallback_stays_canvas_only`.

### OX-09. A failed undo or redo leaves a partial state

**Severity:** Medium. A normal user action that causes this was not found. The test uses fault injection.

**Fix:** `History::peek` gives the next group. Undo and redo apply the group to copies of the code, the canvas, the caret, and the replay queue. The history position moves only after all steps succeed. If a step fails, only the diagnostic changes.

**Tests:** `ox09_failed_mixed_undo_keeps_history_and_canvas`, `ox09_failed_redo_keeps_history_position`.

### OX-12. The CLI has no input size limit

**Severity:** Medium.

**Fix:** `storage::read_normalized` reads at most 5 MiB + 1 byte, then checks the size, decodes UTF-8, and normalizes. The GUI, CLI files, and stdin use it. Input that is too large stops with exit code 3 before the parser runs.

**Tests:** `ox12_parse_rejects_file_over_five_mib`, `ox12_parse_rejects_stdin_over_five_mib`.

### OX-13. One bad setting resets all settings; error text mixes languages

**Severity:** Low.

**Fix:** Settings load field by field. A bad field (for example `lang = "fr"`) gets its default value. The other fields stay. Writeback errors are a type (`WritebackError`) until the view shows them in the current language.

**Tests:** `ox13_invalid_language_preserves_other_settings`, `ox13_writeback_error_localizes_the_reason`.

### OX-14. CI does not check the MSRV or the lock file

**Fix:** A new CI job runs `cargo check --locked --workspace --all-features` with Rust 1.95. Clippy, tests, and release builds use `--locked`.

### OX-15. The macOS package can contain two different binaries

**Fix:** `scripts/package.sh` gets the binary path one time from Cargo's target directory. It copies this binary into the archive and into the `.app`, and `cmp` checks that the two copies are the same. The release job uses a custom target directory to test this. `package.ps1` stops if Cargo fails.

### OX-16. Two versions of `quick-xml`

**Fix:** The test dependency changes from 0.39 to 0.41, the version that Wayland uses. Three fixture readers decode the text that `read_text` returns.

## 4. Not in this change

[Document 10](<10-stability-fixes.md>) fixes OX-04, adds a property test for OX-17, and gives a measurement for OX-07.

| Item | Reason |
| --- | --- |
| OX-04 Save parses the source one time for each new pin | Needs a call counter and a benchmark first. |
| OX-07 The parse queue has no limit | Needs a fake slow worker and frame time measurement. |
| OX-08 History stores full layouts | Needs memory measurement. |
| OX-10 Layout search repeats | Needs benchmarks at 500 to 2,000 elements. |
| OX-11 Allocations in each frame | Needs frame time and allocation measurement in the GUI. |
| OX-17 No fuzz test | A separate task: a property test in each PR and a fuzz job on a schedule. |

## 5. Manual check

CI cannot open the GUI. Do these checks on a real machine:

1. OX-01: Open a sequence diagram. Add a message above an existing message. Before the redraw, change the color of the existing message. The new message must not change.
2. OX-02: Open a file. Change it in another editor and save. Save in oxiuml. The conflict dialog must show. Try each of the four choices. Then use Save As to select a file that is open in another tab. An error must show.
3. OX-03: Open a file with front matter that contains `%% @layout`. Move a box. The YAML text must not change.
4. OX-06: Do the color reset from the symptom above. The close warning must ask about the canvas-only edit.
5. OX-13: Put `lang = "fr"` in the settings file. Start the application. The recent files must stay.

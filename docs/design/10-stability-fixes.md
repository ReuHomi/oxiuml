# 10. Stability fixes (2026-12)

- Status: Implemented (2026-12-22). The manual check on a real machine is open.
- Source: code review and mutation fuzzing (Claude, 2026-12-22). Runtime items OX-18 to OX-21 have a regression test that failed before the fix.
- Language: ASD-STE100 rules apply to this document.
- The [architecture](<05-architecture.md>), [pipeline](<04-pipeline.md>), and [audit fixes](<09-audit-fixes.md>) take precedence if this document disagrees with them.

## 1. Purpose

The release profile uses `panic = "abort"`. Thus one panic stops the application, and the user loses all unsaved work. This document gives the defects that stop, freeze, or isolate the application, and the test that finds more of them. Item numbers continue from document 09.

## 2. Defects and fixes

### OX-18. A rename stops the application if a note has a wide space

**Severity:** High.

**Symptom:** The code has `Note　over A: text`. The space after `Note` is U+3000, which a Korean or Japanese input method can type. The user renames participant `A`. The application stops.

**Cause:** `note` in `writer/references.rs` counted one byte for each separator. U+3000 has three bytes and U+00A0 has two. The next slice was not on a character boundary.

**Fix:** Use the real length of each separator.

**Test:** `ox18_rename_follows_a_note_with_wide_separators`.

### OX-04. The first save of a large diagram freezes the window

**Severity:** Medium. Document 09 deferred this item until a measurement was available.

**Cause:** `oxiuml_sync::write` parsed the full source again after each change. The first save adds one `@layout` line for each box.

**Fix:** Layout changes read only the diagram type and the directive lines. Thus `write` parses again only before a change that uses model spans. The output does not change.

**Measurement:** `oxiuml layout --write` for a chain of classes with no `@layout` lines. Linux container, 4 cores, release build without LTO, one run each.

| Classes | Before | After |
| ---: | ---: | ---: |
| 500 | 1.23 s | 0.10 s |
| 1,000 | 6.54 s | 0.36 s |

**Test:** `ox04_a_batch_writes_the_same_text_as_separate_changes`. This test passes on the old code also. It shows that the output is the same.

### OX-19. Save replaces a symbolic link with a file

**Severity:** Medium.

**Symptom:** The user opens a link to a shared `.mmd` file and saves. The link becomes a separate file, and the shared file does not change.

**Fix:** `storage::destination` finds the target of the link. Save, settings, and export replace the target. If the target does not exist, the link is replaced as before.

**Test:** `ox19_replacement_writes_through_a_symbolic_link` (Unix).

### OX-20. Only the owner can read a new file on Unix

**Severity:** Low.

**Cause:** A temporary file has mode 0600, and the replacement kept that mode. A PNG or JPG export also changed the mode of an existing file.

**Fix:** A new file uses mode 0666 with the umask. All replacements keep the mode of an existing file.

**Test:** `ox20_new_files_use_the_default_mode_and_old_files_keep_theirs` (Unix).

### OX-21. A second launch cannot always give its files to the first window

**Severity:** Medium.

**Cause:**

1. On Windows and macOS, an accepted socket gets the nonblocking mode of the listener. A read before the data arrives then fails immediately. The sender tried again for 3 seconds, so this failed only at times.
2. One `accept` error stopped the listener thread. The first window kept the lock, so each later launch failed until the user closed the window.

**Fix:** `receive` sets the blocking mode, so the timeouts apply. The listener continues after an error.

**Test:** `ox21_handoff_waits_for_data_on_an_inherited_nonblocking_socket`. There is no test for the `accept` error.

### Other changes

- The position of the inline text editor does not use `f32::clamp`. That function panics if rounding puts the right limit before the left edge. No user action that causes this was found.
- Clippy 1.97 reported four errors in `oxiuml-render`. CI uses the stable toolchain, so these errors stop CI.

## 3. Mutation test (OX-17)

`ox17_edits_of_unusual_sources_do_not_panic` changes the 76 reference sources. It replaces spaces and inserts fragments, then plans a move, a font change, a color change, and a rename for each box. A planned edit must apply, and no step can panic. With the old code for OX-18, this test failed in four of five runs. Set `PROPTEST_CASES` to run more cases.

A temporary fuzz program also included layout. For one of 16 inputs, it also drew the diagram as SVG, PDF, and pixels. After the fixes, 320,000 inputs caused no panic. Of these, approximately 62,000 were valid diagrams.

## 4. Not in this change

| Item | Reason |
| --- | --- |
| Crash recovery for unsaved text | A new function. The user must approve the file location, the retention time, and the prompt. |
| `panic = "unwind"` with a guard around the parser | No parser panic was found. This changes the executable size, so measure it first. |
| OX-07 The parse queue has no limit | A parse of 1,000 classes takes approximately 10 ms and the delay is 300 ms. The queue cannot grow in normal use. |
| OX-08, OX-10, OX-11 | No change from document 09. |
| A `%%` line without text in a class diagram is a syntax error | The parser (`merman`) rejects it. Compare it with the Mermaid 12.0 bridge before a change. |
| Thousands of nested namespaces | 400 levels take 0.04 s, but 3,000 levels take more than 15 s in the parser. |

## 5. Manual check

1. OX-18: Do the rename from the symptom above in the editor and on the canvas.
2. OX-21: On Windows and macOS, open 10 files one after the other from the file manager while the window is open. Each file must open in a tab.

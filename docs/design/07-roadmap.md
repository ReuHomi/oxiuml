# 07. Implementation phases

- Status: Draft (for review). Do not start a new implementation phase before the review of design documents 00–06.
- The lead (Claude) prepares the instructions for each phase from the design specifications. The assigned GPT agents implement them.
- The lead reviews the changes and test results before the next phase. Report the results of each phase to the user.
- From P6, ask the user to check the UI.
- The phase 0 parser prototype became `oxiuml-syntax` in P1. The other phase 0 prototypes are deleted.
- Sol is GPT-6.2-Sol. Luna is GPT-6-Luna. The `high` and `max` labels identify the reasoning settings in the phase plan.

| Phase | Work | Owner | Acceptance criteria (see [06](<06-verification.md>)) |
| --- | --- | --- | --- |
| P0 | Identify the physical fonts that the original JRE uses for `SansSerif`. Make tables of text widths. | Lead | **Done (Windows)**. See [measurements](<ref/measure/>). Run the same tool on macOS to get the Mac results. |
| P1 | Implement the parser in `oxiuml-syntax`. | Sol high | JSON matches for the 11 example pairs and 76 official examples. |
| P2 | Implement 5 element types and PNG export in `oxiuml-render`. Read UMLet panel text only in tests. | Sol high | Render reference `.uxf` data as PNG. Compare it with the reference PNG files by the rules in [06](<06-verification.md>). |
| P3 | Implement class and sequence layout in `oxiuml-diagram`. Use the `TextMeasure` implementation from `oxiuml-render`. | Luna max | The element lists for 12 inputs match the reference `.uxf` data. The ported converter tests pass. |
| P4 | Implement directive read and write operations in `oxiuml-sync`. | Sol high | The ported sync and pipeline tests pass. |
| P5 | Implement `apply`, selection, commands, interaction, and history in `oxiuml-diagram`. Do not start a UI. | Luna max | Replay tests pass for attachment, resize, relation edits, and source edit timing. |
| P6 | Implement the shell, editor, and canvas in `oxiuml`. Add English and Korean UI text. Add the CLI with `check` and `parse`. | Luna max | The [UI shell](<01-ui-shell.md>) checklist passes. The user checks the Korean IME. |
| P7 | Add files, native dialogs, close warnings, and settings in `oxiuml`. Add JPG, SVG, and PDF to PNG export. Add CLI `render` and `layout`. | Terra / Sol | The ported application scenarios pass. SVG and PDF use the same shapes as PNG. Check all CLI commands against [Architecture §6](<05-architecture.md#6-command-line-interface>). |
| P7a | Fix the original limits in [Product §5](<00-product.md#5-limits-and-defects-of-the-original-and-their-fixes>). This includes new directives, rename detection, canvas text edits, and one history per document. | Sol / Luna | The examples in [Directive extensions](<contracts-ext.md>) pass round-trip tests. The application reads original `.mmd` files. |
| P8 | Package for Windows and macOS. Do the manual checks and measure performance. | Lead | See [Verification §4 and §5](<06-verification.md#4-performance-criteria>). |

## Status (2026-12-10)

| Phase | Status | Evidence |
| --- | --- | --- |
| P0 | Done (Windows). macOS is open. | `ref/measure/`: 926 of 926 rows match within 0.000006 px. |
| P1 | Done. | 11 contract pairs and 76 bridge references match exactly. |
| P2 | Done. | All 12 reference PNG files pass the comparison in `crates/oxiuml-render/README.md`. |
| P3 | Done. | All 12 reference `.uxf` files match element by element (119 elements). |
| P4 | Done. | 106 of 117 original sync tests ported; the other 11 moved to P5. |
| P5 | Done. | 67 of 70 requested tests ported; the other 3 moved to P7. |
| P6 | Done. | GUI, English and Korean UI, CLI `check` and `parse`. Manual check of the Korean IME is open. |
| P7 | Done. | PNG, JPG, SVG and PDF export; files, single instance, CLI `render` and `layout`. |
| P7a | Done. | Directive extensions, rename migration, canvas text editing, one history per document. |
| P8 | Partly done. | CI on Windows, macOS and Linux; release packaging; performance in `docs/performance.md`; release v0.1.0 (Windows, macOS and Linux packages) on 2026-11-30. Open: macOS and Linux package checks on real machines, manual comparison with the original program, the 21 `TO VERIFY` items. |
| Canvas edit fixes | Done (2026-12-02). | [08](<08-canvas-edit-fixes.md>): D1 to D4 with regression tests. |
| Code audit fixes | Merged (2026-12-10, PR #9). Manual check open. | [09](<09-audit-fixes.md>): 11 of 17 items. OX-01, 02, 03, 05, 06, 09, 12 and 13 have reproduction tests; OX-14, 15 and 16 are CI, packaging and lock changes. Open: the manual GUI check (§5), a release run for the macOS packaging (OX-15), the performance items (OX-04, 07, 08, 10, 11) and fuzz testing (OX-17). |
| Stability fixes | Implemented (2026-12-22). Manual check open. | [10](<10-stability-fixes.md>): OX-04, OX-17 (property test) and OX-18 to OX-21, with regression tests. |
| Crash recovery | Implemented (2026-12-22). Manual check on Windows and macOS open. | [11](<11-crash-recovery.md>): copies of unsaved source, with tests and a Linux GUI check. |

CI runs 228 tests on Linux and macOS and 231 on Windows. Strict clippy is clean.
P1, P2, and P4 can overlap. Use reference data for P2 and directive fixtures for P4 while the parser is in development. Use P0 and P2 for P3. Use P2 for P5.

The tests in each phase use the original reference data. If the original baseline changes, make new reference data and review the differences.

# 08. Canvas edit fixes (2026-12)

- Status: Approved for implementation (2026-12-02).
- Source: functional audit of all canvas edits (Luna, 2026-12-01), checked by the lead.
- Language: ASD-STE100 rules apply to this document.
- The [architecture](<05-architecture.md>) and [directive extensions](<contracts-ext.md>) take precedence if this document disagrees with them.

## 1. Purpose

Some canvas edits do not stay in the source. The canvas shows the edit, but the next redraw from the code removes it. This document gives the cause of each defect, the fix, and the tests. It also gives the work packages for the agents.

## 2. General rule

A canvas edit is one of two types:

1. **Source-backed edit.** The application writes the edit into the code. The edit stays after a redraw, a save, and a reopen.
2. **Canvas-only edit.** The code cannot store the edit. The edit stays until the next redraw. The close warning asks the user about it. This is the behavior of the original program ([original contract, layout comments](<../../_ref/easy-uml/docs/contracts/layout-comment.md>), "edits that cannot be written").

Do not show a menu item for an edit that the source can never store for the selected element. Disable that item. An edit that the source cannot store only in a specific state (for example, a `classDef` color) stays a canvas-only edit.

## 3. Defects and fixes

### D1. A second canvas edit during the parse delay is lost

**Severity:** High. This is the defect that the user reported.

**Symptom:** The user changes the line color of a sequence message. Then, before 0.3 seconds pass, the user changes a color again. The second color goes back to the old color. The same defect applies to all source-backed edits: move, resize, font size, color, and line routes.

**Cause:**

1. The first edit changes the code. `Document::changed` increments `generation`. The parsed result stays at the old generation until the debounced parse completes (`worker::DEBOUNCE`, 300 ms).
2. `Document::commit` makes the plan from `self.parsed`, which is stale.
3. `Document::writeback` rejects a stale parse with `SyncError::StaleParse` (`crates/oxiuml/src/app/document.rs`, `writeback`).
4. `commit` then records the edit as canvas-only. The next parse result redraws the canvas from the code and removes the edit.

**Fix:**

- When the stored parse is stale, parse the current code synchronously and use that result. Use the same result for the plan in `commit` and for the write in `writeback`. The original program did the same thing (`flushPendingStyles`). A parse takes a few milliseconds.
- Do not store this parse in `self.parsed`, and do not change `valid_generation`. The layout on the canvas is for the older parse. The debounced parse result redraws the canvas as before.
- If the current code has a syntax error, keep the current behavior: record a canvas-only edit and show the writeback notice.
- `apply_source_changes` (route reset) uses the same rule.
- Do not change `save`. It already refuses to pin positions from a stale layout.

**Tests:**

- In `crates/oxiuml/src/app/document.rs` tests: make a source-backed canvas edit, then make a second one without a parse result between them. Both edits must be in the code. One undo must remove only the second edit.
- The same test for a sequence message `Foreground` color: two colors on two messages give two attached `%% @style stroke:…` lines.
- A test for a stale parse where the current code is invalid: the edit stays canvas-only and the status is `Notice::Writeback`.

### D2. A new line between an attached `%% @style` and its statement takes the color

**Severity:** Medium.

**Symptom:** The code has `%% @style fill:yellow` on the line above `Note right of A: Target`. The user types a new statement on a new line between the two lines. The color moves to the new statement. The note loses its color.

**Cause:** `Document::track_source_edit` (`crates/oxiuml/src/app/document/tracking.rs`) calls the sync writer only for declarations and class routes. For other edits, it does not send `Change::TextEdited`, so `move_attached` in `oxiuml-sync` does not move the comment.

**Fix:** The editor sends one edit for each keystroke. The line break that separates the directive from its statement is one insertion. Rewrite that insertion so that the new line goes above the directive. Use this rule only for a pure insertion that contains a line break:

- (a) The insertion point is the end of a statement-attached `%% @style` line (a `@style` directive without a target field), and the text starts with a line break. Insert the text after its first line break, plus a line break, at the start of the directive line.
- (b) The insertion point is the start of the line immediately after such a directive, and the text ends with a line break. Insert the same text at the start of the directive line.

Put the caret at the end of the inserted content, on the new line. Keep the edit in one undo step. Do not change other ordinary typing.

**Limit:** If the user types text in front of a statement and then breaks the line in the middle, the directive stays above the first part. The text alone does not show which part is the original statement.

**Tests:** in `tracking.rs`, simulate keystrokes:

- Line break at the end of the directive, then type `A->>A: New` one character at a time. The directive stays immediately above `Note right of A: Target`.
- Line break at the start of the note line (case b).
- The caret position after the line break, and one undo removes only the line break.
- A typed character inside a message text changes only that character.

### D3. A reset of a `classDef` color comes back

**Severity:** Medium.

**Symptom:** Class `A` gets `fill:red` from `classDef warm` and `class A:::warm`. The user selects `Background > Default`. The red color comes back after the redraw.

**Cause:** `commit/styles.rs` (`append`) accepts a `ColorChange::Reset` for a class. The writer removes the `style` properties of the class, but it cannot remove a color that comes from `classDef`. The edit is accepted as source-backed, so the close warning does not ask about it.

**Fix:** Follow the original contract. If the color property that the user resets comes from a `classDef` for that class, do not make a source change for that property, and do not accept the edit. The edit stays canvas-only. The close warning asks about it. Do not write explicit default colors.

**Tests:** In `crates/oxiuml-diagram/tests/canvas/styles.rs`: the symptom example. The commit result has no `Restyled` change for the inherited property, and the edit is not accepted. A reset of a color from a `style` statement only still removes that property.

### D4. Menu items for edits that the source can never store

**Severity:** Low. The edit stays visible until the redraw, so the user thinks that it is saved.

**Items:**

| Selected element | Menu item | Reason |
| --- | --- | --- |
| Sequence message, divider | `Background` | The contract supports only `stroke` for these lines. |
| Sequence message, frame, note, activation, lifeline, divider | `Font size` | No directive stores a font size for these elements. |
| Lollipop relation (`ElementKey::UnpinnedRelation`) | `Foreground`, `Background`, `Font size` | The relation has no stable ID in the source. The original program has the same limit. |

**Fix:**

- Add one public function in `oxiuml-diagram` that tells if the source can store an edit aspect for an element key. For example: `pub fn persistable(key: &ElementKey, aspect: EditAspect) -> bool`. Put it next to `style_target`.
- Use this function in `commit/styles.rs` to replace the local target filters for `Font` and `Fill`. The commit result must not change for the supported cases.
- In `crates/oxiuml/src/app/canvas/actions.rs`, disable `Foreground`, `Background`, and `Font size` when no selected element accepts that aspect. If some selected elements accept it, keep the item enabled. The commit writes only the supported elements, and the other elements stay canvas-only.
- Do not add new directives in this change. A statement-attached `%% @font` is a possible later extension.

**Tests:**

- Unit tests for `persistable`: one row for each element kind and aspect in the table above, and one row for each supported case.
- Existing canvas style tests must pass with no change.

## 4. Work packages

The two packages change different files. Each agent works in its own git worktree and branch from `main`.

| Package | Agent | Defects | Files |
| --- | --- | --- | --- |
| A | Sol | D1, D2 | `crates/oxiuml/src/app/document.rs`, `crates/oxiuml/src/app/document/tracking.rs`. |
| B | Luna | D3, D4 | `crates/oxiuml-diagram/src/commit.rs`, `crates/oxiuml-diagram/src/commit/styles.rs`, `crates/oxiuml-diagram/tests/canvas/styles.rs`, `crates/oxiuml/src/app/canvas/actions.rs`. |

Rules for both packages:

- Do not change files of the other package.
- Each defect has a test that fails before the fix and passes after it.
- Before you report: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace` must pass.
- Do not commit, push, or merge. The lead reviews the diff, commits, and merges.

## 5. Acceptance

- All tests in §3 pass. The full workspace tests and strict clippy pass.
- The lead runs the release build and does these checks on the canvas:
  1. Change the color of two sequence messages quickly. Both colors stay after the redraw.
  2. Drag two class boxes quickly, one after the other. Both positions are in `%% @layout`.
  3. A message has no `Background` item and no `Font size` item.
- Update the status table in [07](<07-roadmap.md>).

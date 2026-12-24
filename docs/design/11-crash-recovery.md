# 11. Crash recovery (2026-12)

- Status: Implemented (2026-12-22). The manual check on Windows and macOS is open.
- Source: item "Crash recovery for unsaved text" in [document 10](<10-stability-fixes.md>). The user approved the location, the retention, and the prompt on 2026-12-22.
- Language: ASD-STE100 rules apply to this document.

## 1. Purpose

A crash, a forced stop, or a power failure must not remove more than approximately one second of source edits.

## 2. Behavior

- **Location:** the `recovery` folder in the settings folder. There is one JSON file for each tab with unsaved source. On Unix, only the user can open the folder.
- **Content:** the source, the path of the `.mmd` file, and the fingerprint of that file when it was last read or saved.
- **Time:** the application copies an edit one second after the first edit that has no copy. More edits do not move this time.
- **Retention:** the application removes the copy when the user saves the file, closes the tab, or undoes all edits. It removes all copies when the user completes the close prompts of the window.
- **Prompt:** at the next start, the application shows the paths and offers Recover and Discard. Enter selects Recover. Escape does not close the prompt. If the user closes the window without an answer, the prompt occurs again at the next start.
- **After Recover:** each document opens with its unsaved mark. Undo goes back to the file on disk. The old copy stays until the user saves the file or closes the tab.

If the `.mmd` file changed or was deleted after the copy, Save shows the usual conflict prompt. If the file already has the recovered source, there is no prompt.

## 3. Design

- `Recovery::update` runs in each frame and compares the open documents with the copies. Thus save, reload, undo, and close need no recovery code of their own.
- A separate thread writes the files, because a write waits for the disk. The replacement is atomic.
- Only the process that holds the instance lock uses the folder. If there is no settings folder, there is no recovery.
- If the application stops without the close prompts, `on_exit` copies the last edits. This can occur on macOS.
- The application does not remove a copy that it cannot read.

## 4. Limits

- Canvas-only edits are not recovered. An `.mmd` file cannot store them.
- The undo history is not recovered.
- If the application cannot write a copy, it reports this only on the standard error output.
- On Unix, a path that is not valid UTF-8 is not stored. The source is recovered as a new diagram.

## 5. Checks

The tests are in `crates/oxiuml/src/app/recovery/tests.rs`. On Linux with a virtual display, this sequence passed: edit, `kill -9`, start, Escape, Enter, save.

Manual check on Windows and macOS:

1. Edit a file and a new diagram. Wait two seconds. Stop the process with the task manager.
2. Start oxiuml. Select Recover. Make sure that the two diagrams open with ` *`.
3. Save one diagram and close the other without saving. Close the window. Make sure that the `recovery` folder is empty.
4. On macOS, edit a file and quit with Cmd+Q. Make sure that a prompt occurs, at the quit or at the next start.

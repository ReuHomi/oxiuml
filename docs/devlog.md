# oxiuml devlog

Daily implementation records. Entries are append-only.

---

## 2026-11-30 — P7, P8 and the first release (v0.1.0)

> Recorded: 23:07

### Implementation

- **P7 renderer** (`34c48fa`): `export_svg` (feature `svg`, own writer, text stays `<text>`) and `export_pdf` (feature `pdf`, `krilla`, embedded font subsets, 0.75 pt per document pixel) in `crates/oxiuml-render`. `ContentRect` moved out of the raster feature and is shared by all back ends. Sequence frame label text now paints above the lifeline bodies.
- **P7 application** (`241541c`): close confirmation (unsaved code, and a separate question for canvas-only edits), save-time pinning of all box positions without a redraw (5 MiB limit checked first), recent files, drag and drop of `.mmd` files, single instance with an authenticated local channel, export menu for four formats, CLI `render` and `layout`, inline canvas text editing with rename migration. The three deferred original tests (caret restoration, save race, save-time size pinning) are ported. `ElementKey` and `ElementKind` implement `Display` with the original spelling (`class:Animal`, `UMLClass`).
- **CI** (`4765c7d`): `.github/workflows/ci.yml` runs rustfmt, strict clippy, all workspace tests, and CLI tests without the GUI on Windows, macOS and Linux. The 11 original contract example pairs moved to `docs/design/ref/contracts`.
- **Release packaging and benchmarks** (`c98b7c9`): `crates/oxiuml/build.rs` (Windows resources), `crates/oxiuml/src/console.rs` (parent console attach for CLI use under the GUI subsystem), `crates/oxiuml/src/startup.rs` (opt-in startup trace), `crates/oxiuml/assets/icon.{png,ico}` (neutral placeholder), Criterion benches in the syntax, diagram and render crates, `scripts/package.ps1`, `scripts/package.sh`, `.github/workflows/release.yml`, `LICENSE`, `docs/install.md`, `docs/performance.md`.
- **Fixes**: eframe `clipboard` and `accesskit` features enabled; Linux font search compile error (`8c02355`); in-body `<<interface>>` drawn once (`ecc37ca`).
- **Documentation**: English README with screenshot and Korean `README.ko.md`; product name `oxiuml` recorded as decided; original customer name removed from the product specification.
- **Repository**: PR #1 to #4 merged into `main` with merge commits; feature branches deleted; repository made public; tag `v0.1.0` released with Windows, macOS (aarch64) and Linux packages.

### Method

- Work split by crate between two agents (Sol: application, sync and diagram; Luna: renderer), with targeted edits only, so that the same files were not changed at the same time. The lead verified each result with the full workspace test run and strict clippy before each commit.
- Stacked pull requests (#1 to #4) were merged bottom-up with merge commits. Each next pull request was retargeted to `main` before its merge. Squash merges were not used, because they would have broken the later stacked branches.
- The release workflow builds a draft release on a `v*` tag; the draft was published after the three package assets were checked.

### Problems

**Copy and paste did not work in the code editor**
- Found: user report; Ctrl+V and Edit > Paste had no effect.
- Cause: the workspace used eframe with `default-features = false`, which removed the `clipboard` feature. `egui-winit` then has no system clipboard, so no `Paste` event is produced and `ViewportCommand::RequestPaste` does nothing.
- Fix: add `clipboard` (and `accesskit`) to the eframe features. Checked in the release build by putting text on the clipboard and sending Ctrl+V to the window.

**CI failed on macOS and Linux only**
- Found: first CI run on pull request #4.
- Cause 1: CI used Rust 1.100.1, where clippy rejects `#[must_use]` on functions that return `ExitCode` (already `#[must_use]`). Local toolchain was 1.99.1.
- Cause 2: Linux-only code in `fonts.rs` used `HOME` after a move. Windows builds never compile that block.
- Fix: remove the redundant attributes; convert `HOME` to a `PathBuf` once. Library crates were then also checked locally with `cargo clippy --lib --target x86_64-unknown-linux-gnu` and `--target aarch64-apple-darwin`.
- Trial: a full cross check with `--all-targets` failed because the Criterion dev-dependency pulls in a C build script (`alloca`).

**Two commits were merged into one and pushed**
- Found: the first `git commit -m` failed silently because PowerShell split a message that contained `"…"`; the second commit then took all staged files.
- Cause: quoting of command-line arguments in PowerShell 5.
- Trial: rewrite the branch and force-push; blocked by the permission policy.
- Fix: recommit in two parts, push under a new branch name (`feat/p7-export-editing`), open the pull request from it, delete the old branch later with user approval. Commit messages are now passed with `git commit -F <file>`.

**Screenshot captured another window**
- Found: the first README capture showed other application windows.
- Cause: `CopyFromScreen` copies the screen; DPI scaling changed the window coordinates, and the window was not in the foreground.
- Fix: process DPI awareness plus `PrintWindow(hwnd, dc, PW_RENDERFULLCONTENT)`, which copies only the window content. The wrong capture was deleted before any commit.

**Release CLI output looked empty**
- Found: `cmd /c "oxiuml.exe --version > file"` gave an empty file.
- Cause: not a defect. `cmd /c` does not wait for a GUI-subsystem program, so the file was read before the program wrote to it.
- Fix of the check: `Start-Process -Wait -RedirectStandardOutput` shows correct output for `--version`, `parse` and `check`.

### Notes

- Reusable pattern: for a Windows GUI-subsystem binary that also has a CLI, use `#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]` and call `AttachConsole(ATTACH_PARENT_PROCESS)` only for CLI arguments. Tests run the debug build, so they do not cover the release subsystem; check release output with a waited, redirected process start.
- Decision: `unsafe_code` is `forbid` in the four library crates and `deny` in the `oxiuml` binary, with one allowed function for `AttachConsole`. A crate-level `forbid` cannot be overridden locally.
- Decision: tests that depend on the Windows fonts of the original program (reference images, layout golden) run on Windows only. Other operating systems have different fonts, so exact equality is not possible there.
- Next change: pin the toolchain or add a scheduled CI run on the newest stable Rust, so that new clippy lints appear before a pull request. Replace the placeholder icon when a logo is chosen. Run the macOS and Linux packages on real machines.

---

## Current status

| Item | Status |
| --- | --- |
| P0 to P7a | `구현 완료` (Windows manual check of the Korean IME and drag feel is open) |
| P8 CI, performance, packaging | `구현 완료` |
| v0.1.0 release (Windows, macOS, Linux packages) | `구현 완료` (only the Windows package was run) |
| macOS font mapping and package check | `미구현` |
| 21 `TO VERIFY` items in the specifications | `보류` (need screenshots of the original program) |
| Logo | `보류` (placeholder until a logo is chosen) |

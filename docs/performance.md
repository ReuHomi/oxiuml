# P8 performance

## Method

- Machine: AMD Ryzen 5 7500F (6 cores, 12 threads), NVIDIA GeForce RTX 4070 SUPER, Windows 11 Home (build 26200), Rust 1.99.1.
- Startup: Start the release GUI with no files five times. Time from entry to `main` to entry to the first `eframe::App::ui` call. This does not include the time to show the frame on the screen.
- Parse and layout: Use the largest reference input by file size ([sequence-all.mmd](../tools/refcapture/extra/sequence-all.mmd), 516 bytes) and a generated diagram with 50 classes and 100 relations. The combined test reads the directives and uses `RenderMeasure`.
- Drag and export: Use the same 500-element diagram (250 classes and 250 relations). Move one class one grid cell. Update the ends of its attached relations. Do not time the initial press or the release. Add the drag CPU time and the time to build a display list for all 500 elements. This sum does not include egui painting or GPU work. Rasterize at 100% scale. The PNG test also builds the display list, encodes the image, and writes it to a temporary file.

## Results

Targets come from [Verification §4](design/06-verification.md#4-performance-criteria). Times are medians.

| Check | Target | Measured | Result |
| --- | ---: | ---: | --- |
| Start to first frame callback | ≤ 500 ms | 281 ms | Pass |
| Parse and lay out 50 classes | ≤ 100 ms | 1.872 ms | Pass |
| Drag one step and build a display list, 500 elements | ≤ 16.7 ms per frame (60 fps) | 1.934 ms | CPU check passes; GUI frame rate not measured |
| One Windows release executable | ≤ 15 MB | 11.65 MB (11,653,120 bytes) | Pass |

Startup runs: 281, 291, 301, 272, and 279 ms.

The [original 50-class test](<../_ref/easy-uml/umlet-standalone/src/test/java/com/easyuml/parser/integration/ClassPipelineTest.java#L214>) allowed 3 s. The original Windows ZIP was 143 MB. The ZIP and executable sizes are for different file types.

| Benchmark | Reference | 50 classes, 100 relations |
| --- | ---: | ---: |
| Parse | 0.211 ms | 1.038 ms |
| Layout with `FixedMeasure` | 0.021 ms | 0.397 ms |
| Layout with `RenderMeasure` | 0.062 ms | 0.647 ms |

| 500-element benchmark | Median |
| --- | ---: |
| Handle and apply one drag step | 0.00213 ms |
| Build the display list | 1.931 ms |
| Rasterize an existing display list | 81.536 ms |
| Export a PNG file | 113.176 ms |

## Repeat the checks

Run `cargo bench --workspace`. Use `median.point_estimate` from each `criterion/**/new/estimates.json` file in the Cargo target directory. The values are in ns.

Run `cargo build --release -p oxiuml`. Find the target directory with `cargo metadata --format-version 1 --no-deps`. Close any open oxiuml windows. In PowerShell, set `$env:OXIUML_TRACE_STARTUP = '1'`. Run `Start-Process <exe-path> -RedirectStandardError <log-path> -PassThru`. Read the `startup: first frame after N ms` line. Stop that process when the line appears or after 5 seconds. Repeat five times. Use the middle value. Use `Get-Item` to read the executable size in bytes.

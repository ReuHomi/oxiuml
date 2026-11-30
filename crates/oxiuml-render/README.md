# oxiuml-render

Drawing, text measurement and export for oxiuml.

- `Fonts` loads the operating system fonts with a per-character fallback chain like the Java composite font. On Windows the order is Arial, then Malgun Gothic (`docs/design/ref/measure/`).
- `Metrics` and `RenderMeasure` give unhinted advances. They match all 926 rows of the original measurement table within 0.000006 px.
- `draw` / `draw_layout` turn `oxiuml_diagram::Element` values into a renderer-neutral `DisplayList` by the rules in `docs/design/02-rendering.md`.
- `rasterize` (feature `raster`) draws a display list with tiny-skia under the Java2D conventions of the original program and exports PNG and JPG.
- `export_svg` (feature `svg`) writes a white-backed, scaled SVG with XML-safe text and explicit system font fallbacks.
- `export_pdf` (feature `pdf`) writes vector geometry and embeds/subsets the loaded system fonts; PDF uses 0.75 pt per document pixel.
- `ContentRect` is shared by all export back ends and describes content bounds before the standard 20 px padding.

## Reference comparison

`tests/reference.rs` reads the 12 reference `.uxf` files that the original program made, draws them, and compares the result with the reference PNG files.

Criteria for each file:

1. The image size is equal.
2. Ink agreement within 1 px is at least 99.5 %, with text regions masked. A pixel agrees when both images have ink (a non-white pixel) at that position or at a neighbor pixel within 1 px, or when both images are white there.
3. The ink bounding box of each text run is within 1 px of the original.

Reason for criterion 2: Java2D and tiny-skia use different antialiasing coverage. The same geometry gives different gray levels on edge pixels. When the comparison requires ink at the same pixel, the score is 98.2 to 99.1 %. All remaining differences are within 1 px of ink in the other image (99.985 to 100 % proximity over the full images). A shape at a wrong position fails criterion 2, because a shape that moves by 2 px or more has no ink neighbor. The test also prints the same-pixel score and the exact-RGB score, and writes diff images to `<target dir>/render-diff/`.

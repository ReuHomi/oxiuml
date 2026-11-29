# oxiuml-sync

Read Mermaid canvas directives with `read(&Parsed)`. `Directives` contains typed positions, sizes, fonts, relation routes, and colors for matching model elements. Legacy sequence indices and statement-attached colors resolve to the same typed target; attached properties take precedence.

Use `write(&SourceText, &Parsed, &[Change])` to plan an edit group. Apply the returned `TextEdit`s in order: each byte range refers to the source after the preceding edits. `Change::TextEdited` applies a source replacement and migrates same-span renames, unambiguous replacement routes, and attached colors on uniquely moved statements. `renames` and `relation_ids` are also available separately.

The writer expects LF and leaves unrelated bytes intact. It uses normal Mermaid styles where possible, with `%% @style` as a fallback for class names Mermaid cannot target. Sequence statements with no distinct physical start line (such as inline activation) keep indexed style comments. Resetting a Mermaid `style` property does not undo a color assigned by `classDef`.

See [directive extensions](../../docs/design/contracts-ext.md).

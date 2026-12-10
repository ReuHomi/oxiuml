# Comment directive extensions

These rules extend the original [layout comment contract](<../../_ref/easy-uml/docs/contracts/layout-comment.md>) for `oxiuml-sync`. See [Product §5](<00-product.md#5-limits-and-defects-of-the-original-and-their-fixes>). The original forms remain valid unless a rule below says otherwise.

## 1. Common rules

- Indentation is optional. Use zero or more spaces after `%%` and one or more spaces between fields. Write one directive per line with LF line breaks.
- Treat a line with invalid fields as an ordinary comment. Do not show a syntax error for that line.
- Do not read or write comment directives inside YAML front matter or Mermaid `%%{ … }%%` initialization blocks. Preserve those blocks when updating directives.
- Ignore a directive without a matching target. Do not automatically delete it.
- For a named target, use its model name, not its display label. The original no-whitespace rule for name fields applies.
- Use the first valid matching directive unless a more specific rule applies. Do not change unrelated text or indentation.
- Use `<properties>` in the form `fill:<color>,stroke:<color>`. Each property is optional. At least one supported color property is necessary. Preserve other properties without applying them.
- Use the color rules in the original contract, §§7 and 9. `fill` sets the background; `stroke` sets the foreground. Use CSS color names and lowercase hexadecimal on write. Expand three-digit hexadecimal colors on read.

## 2. Style on the line above a sequence statement

**Grammar:** `%% @style <properties>`. There is no target field.

**Read:** Use the next physical line as the target. It must contain the start of a supported sequence statement. Do not skip a blank line or another comment. Use the statement's source span, not its position in the model statement list. The supported color properties follow the original contract §9. A statement-attached value takes precedence over a legacy indexed value for the same color property.

**Write:** Write the directive immediately above the statement. Update its supplied properties. Keep the directive with the statement when you move the statement. When you update an indexed style, write the new form. Remove the old property for that target so that a reset cannot restore it. For a default color, remove the property. Remove the directive if it has no properties left.

**Original program:** The original program ignores the new form. It still reads the old target form, for example `%% @style note:3 fill:#ffeeaa`.

```mermaid
sequenceDiagram
    participant A
    %% @style fill:#ffeeaa
    Note right of A: Ready
```

```mermaid
sequenceDiagram
    participant A
    participant B
    %% @style fill:yellow,stroke:#333333
    loop Retry
        A->>B: Request
    end
```

## 3. Relation font

**Grammar:** `%% @font <from> <to> <fromEnd> <toEnd> <line> <ordinal> <font-size>`.

The first six fields are the class relation ID from [the ID contract](<../../_ref/easy-uml/docs/contracts/id-rule.md>). The ordinal starts at 0 in each group of equal first five fields, in source order. The documented `@route` ID limits apply. The font size follows the integer rule for `@font` in the original contract §7.

**Read:** Match all six ID fields. Use the size for the relation text. Ignore a malformed line or a line without a matching relation.

**Write:** Use the original `@font` insertion and update rules, with the complete ID in the target position. For the default size 14, remove directives for that ID.

**Original program:** The original program ignores these new lines. It still reads node `@font` directives.

```mermaid
classDiagram
    Animal <|-- Dog
    %% @font Animal Dog extension none solid 0 18
```

```mermaid
classDiagram
    A ..> B : Uses
    %% @font A B none dependency dotted 0 12
```

## 4. Relation style

**Grammar:** `%% @style <from> <to> <fromEnd> <toEnd> <line> <ordinal> <properties>`. Use the same relation ID as for relation fonts.

**Read:** Match all six ID fields. Apply `stroke` to the relation foreground, which includes the text. Apply `fill` only where the relation renderer uses a background.

**Write:** Use the `@style` insertion and update rules in the original contract §9, with the complete relation ID. Use the applicable class diagram declaration as the last insertion fallback. For a default color, remove that property from all styles for the ID. Delete a line if no properties remain.

**Original program:** The original program ignores these new lines. The relation has its original colors.

```mermaid
classDiagram
    Animal <|-- Dog
    %% @style Animal Dog extension none solid 0 stroke:#333333
```

```mermaid
classDiagram
    A ..> B : Uses
    %% @style A B none dependency dotted 0 stroke:blue
```

## 5. Style for class names that Mermaid `style` cannot target

**Grammar:** `%% @style <name> <properties>`. The name is one field and can contain Korean characters or dots.

**Read:** In a class diagram, match the name to the class's model name. Do not read this as a sequence target or as a relation ID. Apply the supported colors to the class.

**Write:** Use Mermaid `style` if it can target the class name. If it cannot, use the comment form. Follow the `@style` insertion and update rules in the original contract §9 with the class declaration as the last fallback. For a default color, remove that property from all comments for the name. Remove a line if no properties remain.

**Original program:** The original program ignores the new lines. The class has its original colors.

```mermaid
classDiagram
    class 동물
    %% @style 동물 fill:#ffeeaa
```

```mermaid
classDiagram
    class pkg.Item
    %% @style pkg.Item fill:yellow,stroke:#333333
```

## 6. Track a rename or a relation change

**Grammar:** This change adds no directive. It rewrites the names or IDs in existing directives and Mermaid `style` statements.

**Read:** Compare the models before and after one code edit. A new name at the same class or participant declaration range identifies a rename. A removed relation ID and exactly one new ID between the same two classes identify a relation replacement. The class pair does not depend on source order.

**Write:** Update the affected `@layout`, `@size`, `@font`, `@route`, `@style`, and Mermaid `style` targets on rename. Update the name fields in relation IDs and participant style keys when applicable. On relation replacement, move the `@route` to the new ID. If the new ID reverses the endpoints, reverse the route point order and swap the anchors. Do not move a route if the replacement is ambiguous. Apply the source edits as one history group.

**Original program:** The original program reads rewritten directives that use its grammar. It does not track a rename or relation replacement itself. It ignores extension forms.

Class rename at the same declaration range:

```text
class Cat            → class Pet
%% @layout Cat 20 40 → %% @layout Pet 20 40
%% @font Cat 18      → %% @font Pet 18
```

Relation reversal in one source edit:

```text
Animal <|-- Dog
%% @route Animal Dog extension none solid 0 bottom:54 190,120 200,130 top:41

Dog --|> Animal
%% @route Dog Animal none extension solid 0 top:41 200,130 190,120 bottom:54
```

## 7. Sequence message bends

**Grammar:** There is no bend directive for a sequence message. `@route` remains a class relation directive.

**Read:** Calculate message paths from the sequence layout. Do not apply `@route` to a message.

**Write:** Do not allow a message bend operation on the canvas. Do not write a route for a message. Keep inter-participant messages horizontal. Keep the automatic path for a self-message.

**Original program:** The original program also ignores message routes. Its canvas permits bends that it does not save.

```mermaid
sequenceDiagram
    A->>B: Request
```

A drag on this message does not create a bend or change the source.

```mermaid
sequenceDiagram
    A->>A: Retry
```

This self-message keeps its automatic path. It has no user-defined bend.

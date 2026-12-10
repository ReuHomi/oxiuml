# 01. UI shell

The reference is easy-uml `main` at `5a3f233`. Use the standard egui look for the shell. Keep the layout, shortcuts, and retained menus. Match the diagram drawing, not the Swing shell. Do not infer pixel colors or platform styles that the original source does not specify. Source citations refer to the original.

## 1. Window and theme

- The original window title is always `easy-uml`. The application uses its product name. File names and ` *` occur in the tab title, not the window title. The initial position is `(5,5)`, the size is `960×750`, and the window is not maximized. Restore the saved window state if available. [StandaloneGUIBuilder.java:89-105](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/baselet/standalone/gui/StandaloneGUIBuilder.java#L89-L105>) · [Config.java:43-52](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/control/config/Config.java#L43-L52>)
- Original icon reference: program name `UMLet` selects `umlet_logo{16,20,24,32,40,48,64}.png` from the classpath. The files include `_ref/easy-uml/umlet-standalone/src/main/resources/umlet_logo16.png`. The documentation logo is `_ref/easy-uml/docs/images/logo.png`. The executable logo is `_ref/easy-uml/umlet-standalone/src/exe/img/umlet_logo.png`. Do not confuse these with the window icon. **TO VERIFY:** The requested `umlet-res img` path does not exist in the reference checkout. Check the resource directory or an actual icon capture. [StandaloneGUIBuilder.java:151-171](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/baselet/standalone/gui/StandaloneGUIBuilder.java#L151-L171>) · [Program.java:37-49](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/control/enums/Program.java#L37-L49>)
- Original theme reference: macOS uses `javax.swing.plaf.metal.MetalLookAndFeel`. Other standalone platforms use the system look and feel. `ui_manager` overrides it. Flat Darcula and Flat Light are available. **TO VERIFY:** Compare first-run captures on Windows and macOS without settings against the actual UIManager value. Do not implement the Swing theme settings in egui. [Config.java:63-80](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/control/config/Config.java#L63-L80>) · [BaseGUI.java:48-60](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/BaseGUI.java#L48-L60>) · [ConfigHandler.java:84-114](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/control/config/handler/ConfigHandler.java#L84-L114>)
- Original font and tab reference: Swing supplies menu, tab, and general label fonts. The editor uses plain `Monospaced` 13 pt and the status line uses an 11 pt variant of the default font. The diagram uses `SansSerif` 14, not a shell font. The selected tab is white; `tabInsets` is `(0,4,1,0)` and `contentBorderInsets` is 0. The egui shell does not require Swing colors or borders. [CodeEditorPanel.java:110-130](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/CodeEditorPanel.java#L110-L130>) · [Config.java:54-59](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/control/config/Config.java#L54-L59>) · [BaseGUI.java:126-130](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/BaseGUI.java#L126-L130>)

## 2. Layout and tabs

The layout is `[File Edit Help Settings | Search: field | Zoom: list]` above the horizontal split. The code editor is on the left. The diagram tabs and canvas are on the right. The editor has a 10 px margin and vertical gaps of 8 px. It has a title, a scrollable text area, and the status line in that order. Search precedes Zoom. The Zoom list is 80×24 after `Zoom:   `. There is no Mail button or panel. [StandaloneGUIBuilder.java:108-131,174-218](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/baselet/standalone/gui/StandaloneGUIBuilder.java#L108-L131>) · [CodeEditorPanel.java:110-130](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/CodeEditorPanel.java#L110-L130>)

- `code_split_position` defaults to 300. Use 300 for a negative saved value and keep 0 if the editor is collapsed. The editor minimum width is 220. The original uses a one-touch divider and `resizeWeight=0`. On resize, for a nonzero divider location, the maximum is `max(0,maximumDividerLocation)`. The minimum is `min(maximum,max(0,minimumDividerLocation))`. Save divider changes. [CodeEditorPanel.java:114-115,925-965](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/CodeEditorPanel.java#L114-L115>) · [StandaloneGUIBuilder.java:139-148](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/baselet/standalone/gui/StandaloneGUIBuilder.java#L139-L148>)
- Original reference only: `main_split_position` defaults to 600. Its initial value is `max(100, min(windowWidth-min(codeWidth,windowWidth)-220, savedValue))`. Swing creates the palette, properties panel, and custom editor but removes their split from the visible hierarchy. It moves the tabs to the lower part of `mailSplit`. The mail panel starts hidden. Do not create these removed panels in egui. [StandaloneGUIBuilder.java:115-120](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/baselet/standalone/gui/StandaloneGUIBuilder.java#L115-L120>) · [BaseGUIBuilder.java:42-65](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/BaseGUIBuilder.java#L42-L65>) · [Constants.java:126](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/control/constants/Constants.java#L126>)
- The tab strip scrolls. A new tab is `new`. An `.mmd` tab includes the extension. The original removes the final extension for `.uxf`; the application does not open `.uxf`. Append exactly ` *` for unsaved source edits or canvas-only edits. A zoom change does not add the mark. When the user closes the last tab, make a blank tab. [DiagramFileHandler.java:74-81](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/io/DiagramFileHandler.java#L74-L81>) · [DiagramHandler.java:240-255](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DiagramHandler.java#L240-L255>) · [StandaloneGUI.java:76-98](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/baselet/standalone/gui/StandaloneGUI.java#L76-L98>) · [MermaidFileController.java:268-300](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/MermaidFileController.java#L268-L300>)
- The tab close button is 17×17, 7 px from the text. The original uses two black lines, a hover border, and the tooltip `close this tab`. Do not give the button keyboard focus. Press a tab to select it and update the zoom. A right press also selects it. Do not add a tab context menu. [TabComponent.java:30-54,71-85,119-155](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/baselet/standalone/gui/TabComponent.java#L30-L54>) · [TabListener.java:37-50](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/baselet/standalone/gui/TabListener.java#L37-L50>)
- The canvas initially shows each scrollbar as necessary (`AS_NEEDED`). After the extent calculation, each bar is always visible or always hidden (`ALWAYS`/`NEVER`). [DrawPanel.java:72-84,436-448](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DrawPanel.java#L72-L84>)

### Status line

During normal use and input, display one space (` `). See the text table in Section 8. The original `.uxf` status and Node-specific errors are not application messages. The application keeps the last valid diagram after a parse error. [CodeEditorPanel.java:364-365,449-465,506-531,543-553,586-591,644-654](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/CodeEditorPanel.java#L364-L365>) · [StandaloneGUI.java:47-50,183-186](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/baselet/standalone/gui/StandaloneGUI.java#L47-L50>)

If the diagnostic has a span, prefix the message with the line and column. The column display is the zero-based column plus 1. On EOF, append the early-end prefix before the main diagnostic. Select the main message from the four forms in Section 8. Remove repeated expected terms. Keep at most three. In Korean, join them with ` 또는 `. Select `이` or `가` from the last Hangul letter's final consonant. For other characters, use `이(가)`. Ignore tokens without an entry in the table. [ErrorText.java:40-157](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/parser/ErrorText.java#L40-L157>)

## 3. Menus

`⌘` means Ctrl on Windows and Linux, or Cmd on macOS. `—` means no shortcut. Separator rows have no action. A mnemonic is not a shortcut. Keep items enabled unless a rule specifies a condition. [MenuBuilder.java:42-112](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/baselet/standalone/gui/MenuBuilder.java#L42-L112>) · [MenuFactorySwing.java:80-234,317-350](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/menu/MenuFactorySwing.java#L80-L234>) · [MenuConstants.java:7-35](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/control/constants/MenuConstants.java#L7-L35>)

### File

| English | Korean | Shortcut | Condition |
| --- | --- | --- | --- |
| New | New | ⌘N | |
| Open... | 열기... | ⌘O | `.mmd` only |
| Save as MMD | MMD로 저장 | ⌘S | |
| Save MMD as... | MMD로 다른 이름으로 저장... | ⌘Shift+S | |
| Export PNG, JPG, SVG, or PDF... | PNG·JPG로 내보내기... | ⌘E | Show an error for an empty canvas. |
| Separator | | | |
| Close | Close | ⌘W | |
| Recent files | Recent files | — | Prefix paths with 1…9, 0. Update the list on open. |
| Separator | | | |
| Export... | Export... | — | Enable when the canvas has elements. |
| Export as... | Export as... | — | Enable when the canvas has elements. Order: `JPG...`, `PDF...`, `PNG...`, `SVG...`. |
| Separator | | | |
| Exit | Exit | — | |

Do not include Generate, Generate options, Mail (`⌘M`), Options, Print (`⌘P`), UXF save, BMP, EPS, or GIF. The original format order before these removals is BMP, EPS, GIF, JPG, PDF, PNG, SVG. [Constants.java:62](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/control/constants/Constants.java#L62>) · [MenuFactory.java:277-289](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/menu/MenuFactory.java#L277-L289>)

### Edit

| Item | Shortcut | Enable when |
| --- | --- | --- |
| Undo | ⌘Z | The current document can undo. |
| Redo | ⌘Y | The current document can redo. |
| Delete | Delete (macOS shows Backspace; bind both) | The selection is not empty. |
| Separator | | |
| Select All | ⌘A | The canvas has elements. |
| Group | ⌘G | At least two elements are selected. Not all are in groups. |
| Ungroup | ⌘U | The selection is not empty. All selected elements are in groups. |
| Separator | | |
| Copy | ⌘C | The canvas has elements. Copy the full diagram when there is no selection. |
| Cut | ⌘X | The selection is not empty. |
| Paste | ⌘V | The clipboard can supply a diagram element. Start disabled. |

The original can fail to disable Ungroup on an empty selection. Do not copy this case. Undo and redo use one history per document, not separate editor and canvas histories. [MenuBuilder.java:93-97,144-211](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/baselet/standalone/gui/MenuBuilder.java#L93-L97>) · [MenuFactory.java:146-160](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/menu/MenuFactory.java#L146-L160>)

### Help and Settings

Help lists `easy-uml 저장소` and `About easy-uml` in that order. Neither item has a shortcut. The repository URL is `https://github.com/ReuHomi/easy-uml`. The original menu bar puts `Search:   ` and `Zoom:   ` before its removed Mail toggle. [MenuBuilder.java:99-112,180-190](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/baselet/standalone/gui/MenuBuilder.java#L99-L112>)

Settings > Language offers `English` and `한국어`. English is the default. Store the choice as `lang` in the settings file.

### Context menu

An element context menu has these items in order: optional Open Link, Delete, Copy, Cut, Group, Ungroup, Set foreground color, Set background color, Align, Layer, font size, and route reset. The color choices are `default` and the theme colors. Align has Left, Right, Top, and Bottom. Layer has `to back (layer -1)` and `to front (layer +1)`. Align and Group require at least two elements. Layer requires at least one. Ungroup requires a group on the clicked element. There is no custom-element editor. **TO VERIFY:** Compare context menu captures of selected boxes and relations with the product submenu code. See [Interaction §8](<03-interaction.md#8-context-menus>). [BaseGUI.java:68-119](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/BaseGUI.java#L68-L119>) · [MenuFactorySwing.java:281-315](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/menu/MenuFactorySwing.java#L281-L315>) · [StandaloneGUI.java:57-60,360-366](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/baselet/standalone/gui/StandaloneGUI.java#L57-L60>)

## 4. Code editor

Use a scrollable text area with a plain 13 pt monospace font and tab width 2. Do not add line numbers or syntax highlights. Use egui colors; do not assign fixed RGB values from Swing. With editor focus, the editor handles ⌘C/V/X/A and ⌘Z, ⌘Shift+Z, and ⌘Y first. Undo and redo still use the current document history. Use the original grouping of text edits in one input operation (one Swing event-dispatch task). Do not clear history when the user switches tabs. Preserve the equivalent cursor location when a canvas edit updates the text. [CodeEditorPanel.java:63-80,110-130,150-192,233-267,369-395,543-562,779-810](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/CodeEditorPanel.java#L63-L80>)

The macOS editor has 14 bindings when it has focus. Shift selects the corresponding range.

| Key | Action | Key | Action |
| --- | --- | --- | --- |
| Cmd+← | Start of line | Cmd+Shift+← | Select to start of line |
| Cmd+→ | End of line | Cmd+Shift+→ | Select to end of line |
| Cmd+↑ | Start of document | Cmd+Shift+↑ | Select to start of document |
| Cmd+↓ | End of document | Cmd+Shift+↓ | Select to end of document |
| Option+← | Previous word | Option+Shift+← | Select previous word |
| Option+→ | Next word | Option+Shift+→ | Select next word |
| Option+Backspace | Delete previous word | Option+Delete | Delete next word |

Do not add a separate Cmd+Backspace binding. Do not move focus to the removed properties panel. Search activation gives focus to the search field. [CodeEditorPanel.java:194-227](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/CodeEditorPanel.java#L194-L227>) · [StandaloneGUI.java:309-312,355-358](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/baselet/standalone/gui/StandaloneGUI.java#L309-L312>)

## 5. File dialogs and messages

- Use native file dialogs. Open permits multiple `.mmd` files and no all-files filter. The old combined `.mmd` and `.uxf` filter and the `.uxf` filter are reference only.
- Save offers the Mermaid code filter and all files. Suggest the current `.mmd` name or `diagram.mmd`. Export offers PNG by default, JPG (`.jpg`/`.jpeg`), SVG, PDF, and all files. Suggest the MMD base name with `.png`, or `diagram.png`. Change the extension when the user changes the format. The initial folder is `open_file_home`. Remember the selected folder. Confirm before replacing a different existing file. Do not ask on a normal save to the current `.mmd` unless the disk version changed. On a conflict, offer to reload (discarding edits in this tab), save elsewhere, overwrite, or cancel. Do not save over a file owned by another tab. [SwingDialogs.java:22-27,40-111,128-131,158-196](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/SwingDialogs.java#L22-L27>) · [MermaidFileController.java:141-163,188-205](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/MermaidFileController.java#L141-L163>)
- For unsaved source, offer Save, Don't Save, and Cancel; Save is the default. Use the different messages for a new tab and a saved file. For canvas-only edits, offer Close Without Saving and Cancel; Cancel is the default. The canvas-only warning can follow the source warning. The original `.uxf` warning uses the title `easy-uml - {diagram name}`, text `Save changes?`, and platform defaults Yes/No/Cancel. Do not implement that warning. [SwingDialogs.java:114-145](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/SwingDialogs.java#L114-L145>) · [MermaidFileController.java:217-250](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/MermaidFileController.java#L217-L250>) · [DiagramHandler.java:277-289](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DiagramHandler.java#L277-L289>)
- Show errors for failed open, save, export, or an empty export. Report successful open, save, or export with the absolute path. [MermaidFileController.java:97-118,165-177,188-214](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/MermaidFileController.java#L97-L118>)
- Original reference only: the legacy UXF save filter is `UMLet 형식`. Legacy export offers BMP/EPS/GIF/JPG/PDF/PNG/SVG without the all-files filter. It suggests the current file or diagram name. It uses the title `Overwrite File`, text `File already exists! Overwrite?`, and Yes/No. [DiagramFileHandler.java:61-71,97-129,364-375](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/io/DiagramFileHandler.java#L61-L71>)
- About uses the product name and credits. Original reference: `About easy-uml` has a rounded gray 1 px HTML border. It shows `easy-uml`, a UMLet version and GPL v3 credit, the build date, the license statement, and UMLet web and email links. Its HTML uses `#A5C7FF` and bold sans-serif/Arial 12. Do not copy the Swing styling. [AboutDialog.java:22-35](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/menu/AboutDialog.java#L22-L35>) · [about.html:3-32](<../../_ref/easy-uml/umlet-swing/src/main/resources/about.html#L3-L32>)

## 6. Settings and recent files

Use a TOML settings file in the OS configuration folder. Use `directories` to locate it. Keep original key names where possible. Save `lang`, `code_split_position`, recent files, and window bounds. Do not replace normal window geometry with maximized geometry. Add recent files newest first, up to 10 entries.

Original format reference only: `umlet.cfg` is in `UMLet`. Windows uses `%LOCALAPPDATA%/UMLet/umlet.cfg` or the user's home. macOS uses `~/Library/Preferences/UMLet/umlet.cfg`. Linux uses `$XDG_CONFIG_HOME/UMLet/umlet.cfg` or `~/.config/UMLet/umlet.cfg`. The original reads `umlet.cfg.path` first, then the OS path, then `~/UMLet/umlet.cfg`. It saves to the OS path and deletes the legacy file. [Program.java:37-50](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/control/enums/Program.java#L37-L50>) · [Path.java:22-95](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/control/util/Path.java#L22-L95>) · [ConfigHandler.java:173-178,284-298](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/control/config/handler/ConfigHandler.java#L173-L178>)

Original key inventory, not a list of required TOML keys:

```text
program_version, properties_panel_fontsize, ui_scale, export_scale, export_dpi,
default_fontsize, default_fontfamily, show_stickingpolygon, show_grid,
enable_custom_elements, properties_panel_line_wrap, properties_panel_line_numbers,
ui_manager, print_padding, pdf_export_font, pdf_export_font_bold,
pdf_export_font_italic, pdf_export_font_bolditalic, last_export_format,
check_for_updates, secure_xml_processing, open_file_home, save_file_home,
dev_mode, last_used_palette, main_split_position, code_split_position,
right_split_position, start_maximized, mail_split_position, program_size,
program_location, recent_files, mail_smtp, mail_smtp_auth, mail_smtp_user,
mail_smtp_pw_store, mail_smtp_pw, mail_from, mail_to, mail_cc, mail_bcc,
mail_xml, mail_gif, mail_pdf, generate_class_package, generate_class_fields,
generate_class_methods, generate_class_signatures, generate_class_sortings
```

Some original keys are conditional. The original uses `|` between recent files. Its reader uses `addAll` without cutting overlong lists. [ConfigHandler.java:31-82,183-271](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/control/config/handler/ConfigHandler.java#L31-L82>) · [RecentlyUsedFilesList.java:15-26,38-40](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/control/util/RecentlyUsedFilesList.java#L15-L26>)

## 7. Startup and manual checklist

Without file arguments, start with a `new` tab with empty code and an empty canvas. Do not insert an example. The canvas shows the startup text until it has elements. Center the text horizontally. Use at least 25 px at the top. **TO VERIFY:** Compare an original first run without arguments. Start with file arguments or recovery can differ. [CodeEditorPanel.java:85-99](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/CodeEditorPanel.java#L85-L99>) · [Main.java:81-99](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/control/Main.java#L81-L99>) · [StartUpHelpText.java:150-172](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/StartUpHelpText.java#L150-L172>)

The original HTML uses `&#67;trl` and `&#67;md` to prevent platform replacements. **TO VERIFY:** Check original colors, borders, Korean font fallback, and DPI sizes. Capture first run, menus, and file dialogs on default Windows, default macOS, and Flat Darcula. Use these captures as references, not as egui style requirements. [startuphelp.html:19-26](<../../_ref/easy-uml/umlet-swing/src/main/resources/startuphelp.html#L19-L26>) · [StartUpHelpText.java:127-140](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/StartUpHelpText.java#L127-L140>)

Check the window and split, tab changes, menu order, shortcuts, status text, dialogs, and settings. Check save and reopen, close warnings, export, recent files, and Korean IME. See [Verification §5](<06-verification.md#5-manual-checks-last-phase>).

## 8. UI text (i18n)

Menu rows in Section 3 are part of this table. Preserve the original Korean text and punctuation. Braces identify arguments. `\n` is a line break. Reference-only strings do not become application messages. The Korean export text keeps the original wording; the native dialog also offers SVG and PDF.

| Use | Korean | English |
| --- | --- | --- |
| Editor title | `Mermaid 코드` | `Mermaid code` |
| Settings menu | `설정` | `Settings` |
| Language menu | `언어` | `Language` |
| Repository | `easy-uml 저장소` | `easy-uml repository` |
| Font size | `글자 크기` | `Font Size` |
| Default size | `14 (기본)` | `14 (default)` |
| Reset route | `선 자동 경로로` | `Reset to Automatic Route` |
| Status, idle or input | ` ` | ` ` |
| Parser unavailable | `파서를 사용할 수 없다` | `The parser is not available.` |
| Parser start failure | `파서를 시작하지 못했다: {이유}` | `Cannot start the parser: {reason}` |
| Canvas update failure | `캔버스 반영 실패: {이유}` | `Cannot update the canvas: {reason}` |
| Position update failure | `옮긴 위치를 코드에 적지 못했다: {이유}` | `Cannot write the new position to the code: {reason}` |
| Style update failure | `바꾼 크기·색·글자 크기를 코드에 적지 못했다: {이유}` | `Cannot write the new size, color, or font size to the code: {reason}` |
| Route update failure | `바꾼 선 경로를 코드에 적지 못했다: {이유}` | `Cannot write the new route to the code: {reason}` |
| Unsupported statements | `그리지 않은 문장 N개` | `Statements not drawn: N` |
| Position prefix | `{줄}번째 줄 {0부터 센 칸+1}칸: ` | `Line {line}, column {zero-based column+1}: ` |
| EOF prefix | `코드가 중간에 끝났습니다. ` | `The code ends too early. ` |
| Fragment and expected terms | `'{조각}' 다음에 {목록}{조사} 와야 합니다.` | `Expected {list} after '{fragment}'.` |
| Fragment only | `'{조각}' 다음을 이해하지 못했습니다.` | `Cannot read the code after '{fragment}'.` |
| Expected terms only | `여기에는 {목록}{조사} 와야 합니다.` | `Expected {list} here.` |
| No fragment or expected terms | `이 부분을 이해하지 못했습니다.` | `Cannot read this part of the code.` |
| Example with span | `2번째 줄 3칸: 'class' 다음에 이름이 와야 합니다.` | `Line 2, column 3: Expected a name after 'class'.` |
| Example at EOF | `코드가 중간에 끝났습니다. 여기에는 줄바꿈이 와야 합니다.` | `The code ends too early. Expected a line break here.` |
| Expected term separator | ` 또는 ` | ` or ` |
| First declaration | `첫 줄은 classDiagram 또는 sequenceDiagram이어야 합니다.` | `The first line must be classDiagram or sequenceDiagram.` |
| Other error with range | `{줄}번째 줄: {원문}` | `Line {line}: {original message}` |
| Open dialog title | `열기` | `Open` |
| Save dialog title | `Mermaid 코드 저장` | `Save Mermaid Code` |
| Mermaid filter | `Mermaid 코드 (*.mmd)` | `Mermaid code (*.mmd)` |
| Export dialog title | `PNG·JPG로 내보내기` | `Export Diagram` |
| PNG filter | `PNG 그림 (*.png)` | `PNG image (*.png)` |
| JPG filter | `JPG 그림 (*.jpg)` | `JPG image (*.jpg)` |
| SVG filter (new) | `SVG 그림 (*.svg)` | `SVG image (*.svg)` |
| PDF filter (new) | `PDF 문서 (*.pdf)` | `PDF document (*.pdf)` |
| Replace file | `파일명이(가) 이미 있습니다.\n바꾸시겠습니까?` | `The file already exists.\nReplace it?` |
| Buttons | `예` / `아니요` | `Yes` / `No` |
| Close buttons | `저장` / `저장 안 함` / `취소` | `Save` / `Don't Save` / `Cancel` |
| Canvas-only close button | `저장하지 않고 닫기` | `Close Without Saving` |
| Save new tab | `아직 파일로 저장하지 않은 새 다이어그램입니다.\n변경 내용을 저장하시겠습니까?` | `This new diagram has no saved file.\nSave the changes?` |
| Save existing file | `변경 내용을 {이름}에 저장하시겠습니까?` | `Save the changes to {name}?` |
| Open failed | `파일을 열 수 없습니다: {파일명}\n{이유}` | `Cannot open the file: {filename}\n{reason}` |
| Save failed | `파일을 저장할 수 없습니다: {파일명}\n{이유}` | `Cannot save the file: {filename}\n{reason}` |
| Empty diagram export | `내보낼 그림이 없습니다. 먼저 코드를 입력해 그림을 그려 주세요.` | `There is no diagram to export. Enter code to draw a diagram first.` |
| Export failed | `그림을 내보낼 수 없습니다: {파일명}\n{이유}` | `Cannot export the diagram: {filename}\n{reason}` |
| Open success | `열었습니다: {절대경로}` | `Opened: {absolute path}` |
| Save success | `저장했습니다: {절대경로}` | `Saved: {absolute path}` |
| Export success | `내보냈습니다: {절대경로}` | `Exported: {absolute path}` |
| Original About credit | `UMLet ${project.version} 기반 · GPL v3` | `Based on UMLet ${project.version} · GPL v3` |

| Parser token class | Korean | English |
| --- | --- | --- |
| ALPHA/NUM/STR/BQUOTE_STR/ACTOR | `이름` | `a name` |
| NEWLINE | `줄바꿈` | `a line break` |
| EOF | `코드 끝` | `the end of the code` |
| LINE | `'--'` | `'--'` |
| DOTTED_LINE | `'..'` | `'..'` |
| Relation tokens | <code>관계 끝 기호(&lt;\|, *, o, &gt;, ())</code> | <code>a relation end symbol (&lt;\|, *, o, &gt;, ())</code> |
| STRUCT_START/STRUCT_STOP | `'{'` / `'}'` | `'{'` / `'}'` |
| Arrow tokens | `화살표(->> 등)` | `an arrow such as ->>` |
| TXT | `':' 뒤 글` | `text after ':'` |
| end | `end` | `end` |
| MEMBER | `멤버` | `a member` |

| Original startup text (Korean) | English |
| --- | --- |
| 왼쪽 코드창에 Mermaid 클래스·시퀀스 다이어그램 코드를 쓰면 캔버스에 그려집니다. | Enter Mermaid class or sequence code on the left. The diagram appears on the canvas. |
| 캔버스에서 상자를 끌어 옮기면 위치가 코드에 %% @layout 줄로 적힙니다. | Drag a box on the canvas to record its position in a `%% @layout` line. |
| 오른쪽 클릭: 색, 글자 크기, 정렬, 레이어 | Right-click for color, font size, alignment, and layers. |
| Ctrl+S 저장(.mmd) · Ctrl+O 열기 · Ctrl+E PNG·JPG로 내보내기 (Mac은 Cmd) | Ctrl+S Save (.mmd) · Ctrl+O Open · Ctrl+E Export (Cmd on Mac) |
| 예시 코드: https://github.com/ReuHomi/easy-uml | Code examples: https://github.com/ReuHomi/easy-uml |

The canvas-only close warning is one message. Preserve its line breaks and its Korean text.

| Korean | English |
| --- | --- |
| `{이 새 다이어그램 또는 파일명}에 캔버스에서 직접 바꾼 내용이 있습니다.` | `There are direct canvas edits in {this new diagram or filename}.` |
| `(상자의 색·크기, 직접 추가하거나 지운 요소, 선 모양 등)` | `(For example, box colors or sizes, added or deleted elements, or line shapes.)` |
| *(blank)* | *(blank)* |
| `.mmd 파일에는 Mermaid 코드만 저장되므로 이 내용은 닫으면 사라집니다.` | `An .mmd file stores only the Mermaid code. You lose these edits if you close the diagram.` |
| *(blank)* | *(blank)* |
| `지금 보이는 그림이 필요하면 [취소]를 누른 뒤` | `To keep a copy of the current diagram, select Cancel.` |
| `File > PNG·JPG로 내보내기(Ctrl+E)로 그림 파일을 저장하세요.` | `Use File > Export (Ctrl+E) to save the diagram to a file.` |

| Reference only (not an application message) | Korean | English |
| --- | --- | --- |
| UXF status | `.uxf는 코드 없이 그림만 엽니다` | `.uxf opens the diagram without code.` |
| Legacy open filter | `지원하는 파일 (*.mmd, *.uxf)` | `Supported files (*.mmd, *.uxf)` |
| Legacy UXF open filter | `UMLet 그림 (*.uxf) - 코드 없이 그림만 엽니다` | `UMLet diagram (*.uxf) - opens without code` |
| Legacy UXF save filter | `UMLet 형식` | `UMLet format` |
| Node startup | `파서를 시작하지 못했습니다. Node(22.22.2 이상)가 설치되어 있는지 확인하세요. ({원문})` | `Cannot start the parser. Check that Node 22.22.2 or later is installed. ({original message})` |
| Node restart | `파서가 잠시 멈췄습니다. 다음 입력 때 다시 시작합니다.` | `The parser stopped. It restarts when you enter more text.` |

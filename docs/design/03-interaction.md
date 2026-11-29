# 03. Canvas interaction

Match the intended pointer and keyboard operations of the original. The reference is the new `Relation` in `umlet-elements` with `umlet-standalone`. The old `com.baselet.element.old.element.Relation` is reference only. [Architecture](<05-architecture.md>) defines the state machine and history. [Product §5](<00-product.md#5-limits-and-defects-of-the-original-and-their-fixes>) defines fixes.

`g = DiagramHandler.getGridSize()` is the number of screen px per grid cell. Its range is 1–20 and its default is 10 (100%). A document px is a px at 100% zoom. A screen px is a px at the current zoom. Convert pointer offsets and drag deltas to document coordinates for relation hit tests and edits. A distance of one document px is approximately `g/10` screen px. [DiagramHandler.java:309–331](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DiagramHandler.java#L309-L331) · [DiagramHandler.java:343–371,375–461](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DiagramHandler.java#L343-L371) · [Relation.java:105–113,168–185](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/Relation.java#L105-L113)

## 1. Input state machine

### 1.1 Pointer actions

| State or step | Input and condition | Action and next state | Original evidence |
| --- | --- | --- | --- |
| `Idle` | Button press | Set the focus and the current diagram. Store the press position. Send the event to the element or empty-canvas handler. | [UniversalListener.java:52–61](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/UniversalListener.java#L52-L61) · [DiagramHandler.java:262–275](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DiagramHandler.java#L262-L275) |
| `Pressed` | Left button on an element | Select only the element if it is not selected. Keep the current multi-selection if the element is already selected. Ctrl on Windows/Linux or Cmd on macOS toggles selection and can start a lasso. | [GridElementListener.java:163–187](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GridElementListener.java#L163-L187) · [Selector.java:68–98](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/Selector.java#L68-L98) |
| `Pressed` | Left button on empty canvas | Clear the selection. With Ctrl/Cmd, start a lasso if the selection is empty. With Ctrl/Cmd and an existing selection, keep it and return. | [DiagramListener.java:31–53](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/DiagramListener.java#L31-L53) |
| First drag sample | Pointer moves from the element | There is no additional pixel threshold for an ordinary drag. On the first sample, capture the grid position and attachment candidates. Do not move any elements yet. Start movement on the next sample with a nonzero snapped delta. | [UniversalListener.java:89–112](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/UniversalListener.java#L89-L112) · [GridElementListener.java:259–281](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GridElementListener.java#L259-L281) |
| `Lasso` | Ctrl/Cmd drag | If the press was on an element, wait until the pointer leaves the 2 px tolerance rectangle. Then remove the initial element selection. On release, select the elements fully inside the frame. | [GridElementListener.java:59–60,233–250](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GridElementListener.java#L59-L60) · [UniversalListener.java:64–76](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/UniversalListener.java#L64-L76) |
| `DragElements`, `Resize`, or `DragRelationPoint` | Pointer moves | Keep the selection and attachment lists from the start of the gesture. Apply each snapped delta as one command group. Do not add relation ends that approach during the drag. | [GridElementListener.java:259–298,320–341](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GridElementListener.java#L259-L298) · [Stickables.java:41–58](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/sticking/Stickables.java#L41-L58) |
| `Pan` | Middle button on an element | Start the same pan gesture as on empty canvas. The original uses `dragDiagram` to move all elements. See §9.2 for the difference between view pan and document movement. | [GridElementListener.java:147–153](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GridElementListener.java#L147-L153) · [UniversalListener.java:131–149](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/UniversalListener.java#L131-L149) |
| Release | Button release | If a drag occurred, complete the move. Remove applicable straightened relation points. Reset the gesture and update the canvas and scrollbars. | [GridElementListener.java:202–231](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GridElementListener.java#L202-L231) · [MoveEnd.java:14–18](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/command/MoveEnd.java#L14-L18) · [Relation.java:115–121](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/Relation.java#L115-L121) |

### 1.2 Relation hit order and cursors

| Priority | Hit area | Action and cursor | Size at 100% zoom |
| ---: | --- | --- | --- |
| 1 | Center drag box | Move the relation; `MOVE` | 12×12 px |
| 2 | Relation point rectangle | Move that point; `HAND` | 20×20 px, from the radius constant 10 |
| 3 | Distance to a segment less than the limit | A drag inserts a bend; `CROSS` | Distance <5 px |
| 4 | None of the above | No action; default cursor | — |

The center drag box has priority over a point. Apply the scale `g/10` to get approximate screen sizes. These are class relation edit actions. Do not apply the bend action to sequence messages. [RelationPointHandler.java:33–46,54–78,80–92](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/helper/RelationPointHandler.java#L33-L46) · [RelationPoint.java:6–35](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/helper/RelationPoint.java#L6-L35) · [RelationPointHandlerUtils.java:33–40](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/helper/RelationPointHandlerUtils.java#L33-L40) · [RelationPointConstants.java:3–8](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/helper/RelationPointConstants.java#L3-L8) · [Relation.java:168–185](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/Relation.java#L168-L185)

## 2. Hit tests, layers, and cursors

| Item | Rule | Original evidence |
| --- | --- | --- |
| Element or relation | Test selectable points. Do not use the full relation bounds as its hit area. Only the drag box, the points, and the segments count. Use the same test for overlaps. | [ComponentSwing.java:56–79](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/element/ComponentSwing.java#L56-L79) · [Relation.java:123–133](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/Relation.java#L123-L133) |
| Layer order | A higher `layer` covers a lower layer. The default is 1 for a relation and 0 for other elements. On the same layer, prefer the smaller component. A singly selected relation can retain selection when it overlaps other relations. | [LayerFacet.java:13–20](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/facet/common/LayerFacet.java#L13-L20) · [ElementUtils.java:24–68](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/element/ElementUtils.java#L24-L68) |
| Draw order | Draw the higher layer in front. The original updates the Swing layer from the element's UMLet layer before it draws. | [DrawPanel.java:502–516](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DrawPanel.java#L502-L516) · [LayerFacet.java:17–20](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/facet/common/LayerFacet.java#L17-L20) |
| Node resize edge | Use 0–5 screen px at the left or top, and the last 5 screen px at the right or bottom. `NORESIZE` and `AUTORESIZE` do not permit manual resize. Use the hand cursor inside. Use N/NE/E/SE/S/SW/W/NW at the edges and corners. | [NewGridElement.java:219–244,532–569](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/NewGridElement.java#L219-L244) · [GridElementListener.java:103–117](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GridElementListener.java#L103-L117) |
| Equal overlap | The original result can depend on the `DrawPanel` list or Swing component order. **TO VERIFY:** Test whether the original guarantees a stable order for equal-size hits on the same layer. | [ElementUtils.java:32–68](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/element/ElementUtils.java#L32-L68) · [DrawPanel.java:214–239](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DrawPanel.java#L214-L239) |

## 3. Selection

| Input | Action |
| --- | --- |
| Click | Replace the selection if the element is not selected. If it is selected, keep the multi-selection and make that element dominant. |
| Ctrl/Cmd click | Toggle the element and all members of its group. The press can also start a lasso. If it does not start a lasso, treat it as a toggle. |
| Empty-canvas click | Clear the selection, except when Ctrl/Cmd is down and the selection is not empty. |
| Lasso | Select elements with bounds fully inside the frame. Also select their group members outside the frame. |
| Select All | Select every element on the canvas. Apply the usual group rule. |
| Group / Ungroup | Add a new group ID to the selected elements, or remove the existing group ID. Selecting or clearing one member applies to all members. |
| Sequence elements | Use the typed group that corresponds to `group=seq-<name>` for the head, lifeline, and activation bars. Omit the group if the name contains whitespace. Do not apply this rule to messages or notes. |

[Selector.java:20–65,86–105](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/Selector.java#L20-L65) · [SelectorOld.java:65–103](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/SelectorOld.java#L65-L103) · [NewGridElement.java:218–221](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/NewGridElement.java#L218-L221) · [SequenceDiagramConverter.java:140–155](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/sequence/SequenceDiagramConverter.java#L140-L155) · [PanelText.java:21–31](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/sequence/PanelText.java#L21-L31)

## 4. Drag a node with attached relation ends

| Rule | Action |
| --- | --- |
| Grid snap | Quantize the old and new pointer coordinates with `g * ((p - g/2) / g)`. Move by the difference. Integer division truncates toward zero. Each node drag delta is a multiple of `g`. The zoom uses the same `g`. |
| First sample | Capture the selection and attachment candidates without a move. Use only that snapshot for later samples. Move the complete multi-selection in one command group. |
| Find relation ends | If Shift is not down, scan relations outside the selection. Capture ends whose distance from a node attachment edge is **less than 9 document px**. Only point 0 and the last point can attach. |
| Move an attached end | Move only the captured point indices. Match each changed edge of the new attachment polygon to the nearest applicable old edge. Apply the edge delta to the point. Do not attach new ends along the path. |
| Resize with an attached end | Adjust captured points to the new edge. If the point is beyond the new edge length, put it on the nearer edge end. The old relation path disables attachment during resize; do not use that path. |
| Keep selection separate | Selecting a node does not select its relations. Move only their attached ends. Omit selected relations from the attachment candidates to prevent a double move. |
| Unattached relation | An end outside the 9 px limit at the start does not follow the node during move or resize. |
| Shift | Disable all attachment while Shift is down. For a diagonal resize, make `diffX` and `diffY` equal in the drag direction. This does not preserve the original aspect ratio. Enable attachment again when Shift goes up. |

[UniversalListener.java:100–112](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/UniversalListener.java#L100-L112) · [GridElementListener.java:259–298](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GridElementListener.java#L259-L298) · [GridElementListener.java:284–298](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GridElementListener.java#L284-L298) · [DrawPanel.java:222–229](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DrawPanel.java#L222-L229) · [Stickables.java:23–39](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/sticking/Stickables.java#L23-L39) · [Stickables.java:41–68,85–158](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/sticking/Stickables.java#L41-L68) · [NewGridElement.java:398–469](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/NewGridElement.java#L398-L469) · [RelationPointList.java:179–181](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/helper/RelationPointList.java#L179-L181) · [GUIListener.java:22–25,98–103](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GUIListener.java#L22-L25) · [NewGridElement.java:408–459](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/NewGridElement.java#L408-L459)

**TO VERIFY (zoom units):** The candidate limit is `DEFAULT_GRID_SIZE - 1`, or 9 document px. For attachment updates the original passes `getGridSize()` as the maximum distance. The polygon uses document coordinates. Exact attachments are not affected. Test edge association during resize at different zoom levels for near or unusual inputs. [Stickables.java:23–39,41–58](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/sticking/Stickables.java#L23-L39) · [NewGridElement.java:255–262,464–468](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/NewGridElement.java#L255-L262)

## 5. Resize

| Item | Action |
| --- | --- |
| Direction | Use LEFT/RIGHT for the left or right 5 px band. Use UP/DOWN for the top or bottom 5 px band. Combine the directions at corners. Do not use these bands for `NORESIZE` or `AUTORESIZE`. |
| Minimum | Each side is at least `2*g` screen px (20 px at 100%). At the left or top, reject the position and size change on an axis that would go below the minimum. At the right or bottom, stop at the minimum. |
| Delta | Quantize `x/y/w/h` changes to the grid for the drag direction. On a diagonal Shift resize, use the larger axis movement to make `diffX` and `diffY` equal with the drag direction. The original calls this “Proportional Resize.” It does not preserve the original width-to-height ratio. |
| Attached ends | Use the relation ends captured at the start. Keep them attached to the changed polygon. |

[NewGridElement.java:224–244,408–459,481–498](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/NewGridElement.java#L224-L244) · [GridElementListener.java:268–275](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GridElementListener.java#L268-L275) · [OldResize.java:71–99,146–162](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/command/OldResize.java#L71-L99)

## 6. Relation edits

| Operation | Rule |
| --- | --- |
| Drag an end or intermediate point | All points use the same 20×20 document px hit rectangle. Store the point index. Keep it if the cursor passes over a different point. There is no separate detach gesture state. |
| Drop an end | A drop over a different node does not change the model `from` or `to`. Find the nearest side on the original endpoint box and clamp the offset to that side. Use TOP, BOTTOM, LEFT, RIGHT in that order for equal distances. Use this anchor when the path redraws or an unwritten path reattaches. Do not snap to a node live during the drag. |
| Add a bend | A drag less than 5 document px from a class relation segment inserts a snapped point after the segment start. Move it during the same drag and retain its index. |
| Remove a point | On release, if the relation has more than 2 points, check all internal points. Remove each point less than 5 document px from the line through its neighbors. Rebuild the indices. |
| Move a relation | Drag the 12×12 document px box at the middle of the relation's total length. Move the complete relation element. |
| Relation text | The hit states are `DRAG_BOX`, `RELATION_POINT`, `LINE`, and `NOTHING`. There is no separate label hit. **TO VERIFY:** Check that the current product does not drag labels like a legacy relation or facet text edit. |
| Sequence messages | Do not permit manual bends. Use the automatic path, including the automatic self-message path. Do not write a message `@route`. |

[Relation.java:88–102,104–145](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/Relation.java#L88-L102) · [RelationPointHandler.java:54–78,94–120](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/helper/RelationPointHandler.java#L54-L78) · [RelationPointList.java:34–58,109–134,155–187](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/helper/RelationPointList.java#L34-L58) · [RelationRoute.java:87–145,147–169](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/classdiagram/RelationRoute.java#L87-L145) · [DiagramApplier.java:783–814,925–953](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L783-L814)

### Old relation path (reference only)

The original `DiagramApplier` creates an `ElementSpec` with `ElementFactorySwing.create`. `DiagramHandler` connects only old `Relation` objects to `OldRelationListener`. The old path applies to legacy UMLet fixtures. The handler uses a point radius of 15×zoom and a whole-line drag box of 12×zoom. Its insert test is `distance(p,a)+distance(p,b) < distance(a,b)+5`. It uses the same approximation to remove an internal point on release. This differs from the new relation's distance test of `<5`. If all points coincide, the original old handler reverses the last move and deletes the relation. [DiagramApplier.java:355–365](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L355-L365) · [DiagramHandler.java:262–275](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DiagramHandler.java#L262-L275) · [OldRelationListener.java:118–161,184–244](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/OldRelationListener.java#L118-L161) · [old Relation.java:644–678](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/element/old/element/Relation.java#L644-L678)

## 7. Keys, zoom, and pan

| Input | Action |
| --- | --- |
| ↑ ↓ ← → | Move selected elements by one current grid cell `g`. If none are selected, move all elements. Use one command group. Do nothing for an empty diagram. Write applicable position changes immediately. |
| Delete / Backspace | Delete selected elements. Bind both keys. Show Backspace on macOS. |
| Ctrl/Cmd+C, X, V, A | Copy, Cut, Paste, Select All. Copy the whole diagram if nothing is selected. Paste uses the visible location and the original UMLet paste offset. |
| Ctrl/Cmd+G, U | Group / Ungroup. Group requires at least 2 elements. Ungroup removes the selected group property. |
| Ctrl/Cmd+Z, Y | Undo / Redo in the current document history. The editor also handles Shift+Z with Ctrl/Cmd when it has focus. |
| `+`, `-` | Change `g` by 1 (10%). Use the range 1–20. The original code tests the key without Ctrl, despite its comment. |
| Cut | Copy selected elements and remove them. Do nothing if none are selected. Undo restores the original zoom and origin coordinates and selects the restored elements. |
| Ctrl/Cmd + wheel | For each wheel step, use `g - wheelRotation`. Keep the pointer as the zoom center. |
| Wheel / Shift+wheel | Scroll vertically or horizontally, respectively. The scrollbar unit increment is 50 px. |
| Empty-canvas drag | Pan the view. The original moves all visible elements by the same delta instead of moving the scrollbar. |
| Middle-button drag on an element | Pan with the same effect. This is distinct from wheel or scrollbar movement. |

[GUIListener.java:19–103](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GUIListener.java#L19-L103) · [MenuFactorySwing.java:194–233](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/menu/MenuFactorySwing.java#L194-L233) · [Copy.java:9–27](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/command/Copy.java#L9-L27) · [Cut.java:19–65](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/command/Cut.java#L19-L65) · [Paste.java:25–98](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/command/Paste.java#L25-L98) · [DrawPanel.java:79–88,598–602](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DrawPanel.java#L79-L88) · [DiagramListener.java:63–85](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/DiagramListener.java#L63-L85) · [UniversalListener.java:131–149](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/UniversalListener.java#L131-L149) · [CodeEditorPanel.java:122–147,175–192](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/CodeEditorPanel.java#L122-L147)

## 8. Context menus

| Location or menu | Items and conditions |
| --- | --- |
| Empty canvas | Paste and the applicable standalone New, Open, Close, Recent, and Export commands. Remove legacy UXF save, Mail, and Print. |
| Element or relation | If the clicked element is not selected, select it only. Make it dominant. Offer Delete, Copy, Cut, Group, Ungroup, foreground and background colors, Align, and Layer. Group and Align need at least 2 elements. Ungroup needs a group on the clicked element. Align offers Left, Right, Top, and Bottom. Layer moves down or up. An element with a link gets Open Link. Do not include legacy Edit Selected for custom elements. |
| Font size (`글자 크기`) | Offer 10, 12, 14 (default), 16, 18, 20, 24, 28, and 32. Remove the explicit font-size setting for 14. Apply the choice to all selected elements. |
| Reset route (`선 자동 경로로`) | Enable for a selected generated class relation with a `%% @route` comment. Delete that comment to restore its automatic path. |
| Color and font on a class relation | The color choices are `default` and the current theme colors. Apply colors and font size to all selected elements. The original keeps them for the same relation ID on redraw but does not save them. Write relation `@font` and `@style` in the new application. |

[DiagramPopupMenu.java:11–43](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DiagramPopupMenu.java#L11-L43) · [GridElementListener.java:120–132,134–160](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GridElementListener.java#L120-L132) · [BaseGUI.java:72–119](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/BaseGUI.java#L72-L119) · [StandaloneGUI.java:355–367](../../_ref/easy-uml/umlet-standalone/src/main/java/com/baselet/standalone/gui/StandaloneGUI.java#L355-L367) · [MenuFactorySwing.java:281–314](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/menu/MenuFactorySwing.java#L281-L314) · [FontSizeMenu.java:23–52,60–83](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/FontSizeMenu.java#L23-L52) · [RouteMenu.java:12–35](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/RouteMenu.java#L12-L35) · [DiagramApplier.java:337–395,620–633,685–705](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L337-L395)

## 9. Source updates and undo/redo

### 9.1 Time and order

| Condition | Action in the application | Original reference |
| --- | --- | --- |
| Release after a drag on a generated element | Complete the geometry first, including `MoveEnd` and relation point cleanup. Apply style changes, then route changes, then layout changes. Update the position baseline last. Write all resulting text edits as one history group. | The original `MoveListener` schedules `reportStyles()` → `reportRoutes(source)` → `reportMoves()` with `SwingUtilities.invokeLater` and updates `seenPositions`. |
| Command, undo, or redo without a mouse press | Update source positions for completed arrow-key and other document moves. Apply style and route edits for the applicable commands. Undo and redo restore the applicable source and canvas-only state. | The original calls `absorbWholeMove()` first. On the next event-dispatch turn it calls `reportStyles()` → `reportRoutes(null)`, with no `reportMoves()`. It can delay arrow-key position writes until save. |
| Record fixed positions before save | Calculate style, position, and route changes in that order. Check the 5 MiB limit before applying the source edits. Do not redraw. Update the baseline. | `pinBoxPositions` calls `CanvasStyles.write`, `CanvasMoves.writeAll`, and `RouteComments.writeAll`. |
| Mermaid edit | Send a parse request. On success apply the directives and new layout. Keep document history. | The original `DocumentListener` requests a parse. `DiagramApplier.apply` replaces elements and clears canvas history. |

[DiagramApplier.java:247–265](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L247-L265) · [GridElementListener.java:202–231](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GridElementListener.java#L202-L231) · [MoveEnd.java:14–18](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/command/MoveEnd.java#L14-L18) · [DiagramApplier.java:127–168](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L127-L168) · [CodeEditorPanel.java:680–739](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/CodeEditorPanel.java#L680-L739) · [DiagramApplier.java:278–419](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L278-L419)

| Edit | Source form and scope |
| --- | --- |
| Box position | `%% @layout <name> <x> <y>` for class and participant heads with no space in the name. Use the absolute top-left position at 100% zoom. The reference conversion is `round(local × 10/g) + origin`. |
| Size and font | `%% @size` and `%% @font`. Use integer dimensions and font sizes. Use the 6-field class relation ID for relation font. |
| Class color | Use Mermaid `style`, or `%% @style <name>` where Mermaid `style` cannot target the name. |
| Sequence color | Use `%% @style`. Put the comment above a statement target. Read the old indexed form. |
| Relation path | `%% @route <relation ID> <from side:offset> <absolute bends> <to side:offset>`. Delete the directive to restore the automatic route. An attached end that only follows a box move does not count as a path edit. For a relation without a saved route, write it only after a direct drag or a bend change. |
| Box text | Double-click to edit the name or members. Apply the edit to the source span. Track applicable renames as specified in [Directive extensions](<contracts-ext.md>). |
| Other edits without a source form | Mark them as canvas-only edits. Warn before close. Report lost edits on redraw. |

[CanvasMoves.java:28–45,48–63,75–104](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/sync/CanvasMoves.java#L28-L45) · [LayoutComments.java:62–120](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/sync/LayoutComments.java#L62-L120) · [CanvasStyles.java:14–16,136–204,240–309](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/sync/CanvasStyles.java#L136-L204) · [RouteComments.java:66–84,87–143](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/sync/RouteComments.java#L66-L84) · [DiagramApplier.java:760–814,925–953](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L760-L814) · [CodeEditorPanel.java:534–563,871–887](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/CodeEditorPanel.java#L534-L563)

### 9.2 View pan and document movement

- The original empty-canvas and middle-button drags use a `Move` macro for all elements. This is not a scrollbar change. Wheel and scrollbar operations move the viewport. [DiagramListener.java:63–67](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/DiagramListener.java#L63-L67) · [UniversalListener.java:131–149](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/UniversalListener.java#L131-L149) · [DrawPanel.java:598–602](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DrawPanel.java#L598-L602)
- The original `wholeShift(before, after)` checks for the same nonempty set of tracked class and participant names. If all move by one nonzero `(dx,dy)`, it updates `shownPositions` and does not write `@layout`. [DiagramApplier.java:198–244](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L198-L244)
- In the original, empty-canvas drags do not call the generated-element `MoveListener`. The whole-shift test absorbs them. A move from a generated element sets `pressed` and calls `reportMoves()` on release. Thus a middle-button pan on a generated element can write `@layout`. A pan from a manual element can instead use the whole-shift test. [DiagramApplier.java:157–168](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L157-L168) · [DiagramApplier.java:247–265](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L247-L265) · [DiagramApplier.java:373–377](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L373-L377) · [GridElementListener.java:147–153](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GridElementListener.java#L147-L153) · [DiagramApplier.java:1111–1125](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L1111-L1125)
- The original left-button release path reports the positions of generated boxes even if all boxes move by the same delta. [DiagramApplier.java:247–265,1111–1125](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L247-L265)
- If the original tracks only one box, a non-mouse move of that box meets the whole-shift test. Relative positions cannot distinguish a canvas-only move of one box. [DiagramApplier.java:477–489](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L477-L489) · [GUIListener.java:71–87](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GUIListener.java#L71-L87)
- In the application, use the gesture to distinguish view pan from document movement. Do not write `@layout` for view pan. Write it for a command that changes node positions, including a move of one tracked box.

### 9.3 Undo and redo

- Use one history per document. Put code and canvas entries in this history. A source change from a generated element is a code entry. Use a `Canvas(Command)` entry only for state without a source form. Do not clear history on redraw. See [Architecture §5](<05-architecture.md#5-history-undo-and-redo>).
- When the user adds an edit after undo, discard the redo entries that follow the current entry. The original controller updates its cursor after execute and calls the command listeners after undo and redo. [Controller.java:24–78](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/command/Controller.java#L24-L78)
- Group one pointer drag into one undo step. In the original, macro samples can merge when the command structure is the same. A move must have the same element, position mode, attachment map, and Shift state. `MoveEnd` belongs to the same group. [Macro.java:19–39,42–86](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/command/Macro.java#L19-L39) · [Move.java:134–153](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/command/Move.java#L134-L153) · [MoveEnd.java:21–31](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/command/MoveEnd.java#L21-L31)
- Retain the old and new bounds and attachment changes for inverse canvas commands. The original also keeps additional properties and accounts for zoom in undo and redo. [NewGridElement.java:464–469,500–524](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/NewGridElement.java#L464-L469)
- Original reference only: `DiagramApplier.apply/clear` clears canvas history on redraw. The editor then restores source and redraws. A source directive from a mouse edit can be undone as text instead of as an inverse `Move`. The original menu tries canvas history before editor history. Do not copy this order or the reset. [DiagramApplier.java:414–419,470–475,1088–1097](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L414-L419) · [CodeEditorPanel.java:77–80,147–148,234–322](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/CodeEditorPanel.java#L77-L80) · [MenuFactory.java:146–160](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/menu/MenuFactory.java#L146-L160)

## 10. Rust rules and replay tests

| Area | Rule |
| --- | --- |
| Pointer snapshot | Use `Gesture` variants from [Architecture §3.3](<05-architecture.md#33-oxiuml-diagram>). Keep the pressed target, start point, selection keys, resize direction, and attachment indices only where necessary. Do not look for new targets during a drag. |
| Coordinates and snap | Keep `g∈[1,20]` with default `10`. Use `View::to_doc` and `View::to_screen` for conversions. Use `snap(p,g)=g*((p-g/2)/g)` with division toward zero. Delta=`snap(new)-snap(old)`. Use `round(local*10/g)+origin` for the original layout coordinate comparison. |
| Hit tests | Test selectable hits by layer. Use a 5 screen px resize band. At 100% use the 12×12 drag box, 20×20 point box, and segment distance <5 px. Use `DRAG_BOX > RELATION_POINT > LINE > NOTHING`. |
| Selection and group | Support click, Ctrl/Cmd toggle, Shift attachment control, the 2 px lasso tolerance, and full group selection. |
| Attachment | Build the document-space box polygon. Capture the relation ends 0 and last at distance <9 px. Do not include selected relations. Map the captured indices to changed polygon edges. Check the zoom case in §4. |
| Resize | Use the 5 screen px band and the `2*g` minima. Reject LEFT/UP changes below the limit. Clamp RIGHT/DOWN. Apply `diffX==diffY` for a diagonal Shift resize. Use the initial attachment map. |
| Relation drag | Retain the point index. Insert a snapped bend on a segment drag and remove internal points with neighbor-line distance <5 px at release. Use the original endpoint box and the nearest side. |
| Event order | Finish geometry on pointer release, then make the source edits in the order styles → routes → layout. Complete non-pointer position changes with source edits also. |
| Pan | Keep pan separate from document movement. Do not emit a layout directive for pan. |
| Source update | Use `@layout`, `@size`, `@font`, `@route`, Mermaid `style`, and `%% @style` with the extension rules. Treat only edits without a source form as canvas-only. |
| History | Group drag samples. Include attachment changes in an inverse canvas command. Discard redo entries on a new edit after undo. Retain history after a reparse. |

1. Drag a box. Check that only the relation ends attached at the start follow it. Its bends stay fixed.
2. Select two nodes and drag them. Check that both attached ends move in the same group.
3. Test the inside and outside of the 9 px limit at 50%, 100%, and 200% zoom.
4. Test every resize edge and corner, the minimum size, and the Shift rule `diffX==diffY`. Do not require aspect-ratio preservation.
5. Drag a class relation segment to insert a bend. Check removal of straightened points on release. Check that a sequence message cannot bend.
6. Test Ctrl/Cmd toggle, the lasso, and the sequence group selection.
7. Check that empty-canvas and middle-button pan do not add `@layout`. Check that a generated element drag writes positions on release.
8. Test undo and redo before and after a reparse. Verify that a redraw does not clear history.

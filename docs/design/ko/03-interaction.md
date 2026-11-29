# 캔버스 상호작용 명세 (원본 동작 기준)

> **목적:** Rust 재구현의 포인터·키보드·되돌리기·Mermaid 역방향 동작을 UMLet 원본과 맞춘다. 아래의 “현재 앱”은 `_ref/easy-uml`의 `umlet-standalone`이 `umlet-elements`의 새 `Relation`을 사용하는 경우다. 구형 `com.baselet.element.old.element.Relation` 리스너는 별도로 표시한다. 확인된 사실과 확인할 점을 구분했다.
>
> **좌표 용어:** `g = DiagramHandler.getGridSize()`는 화면 px/격자 칸이고 1–20, 기본 10(100%)이다. 좌표의 `기본 줌`은 100% 기준 px, `현재 px`는 화면에 표시되는 줌의 px다. 새 관계 hit/edit는 포인터 상대좌표와 drag delta를 기본 줌 기준으로 환산한 뒤 검사한다. 따라서 관계 hit 임계값은 기본 줌 px로 읽고 화면 크기는 대략 `g/10`배로 환산한다. [DiagramHandler.java:309–331](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DiagramHandler.java#L309-L331), [DiagramHandler.java:343–371,375–461](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DiagramHandler.java#L343-L371), [Relation.java:105–113,168–185](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/Relation.java#L105-L113)

## 1. 입력 상태 머신

### 1.1 노드·새 관계 공통 포인터 상태

| 상태 | 입력/조건 | 처리 및 다음 상태 | 근거 |
|---|---|---|---|
| `Idle` | 버튼 누름 | 포커스·현재 다이어그램을 지정하고, 누른 위치를 보관한다. 노드/관계 위면 해당 요소 리스너, 빈 캔버스면 `DiagramListener`가 받는다. | [UniversalListener.java:52–61](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/UniversalListener.java#L52-L61), [DiagramHandler.java:262–275](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DiagramHandler.java#L262-L275) |
| `Pressed` | 왼쪽 버튼 + 요소 | 무수정 클릭은 그 요소만 선택(이미 다중 선택 안에 있으면 현재 다중 선택 유지). META 키(Windows/Linux Ctrl, macOS Cmd)는 선택 토글 겸 라쏘 시작 후보가 된다. | [GridElementListener.java:163–187](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GridElementListener.java#L163-L187), [Selector.java:68–98](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/Selector.java#L68-L98) |
| `Pressed` | 왼쪽 버튼 + 빈 캔버스 | 선택 해제 후, META 키가 눌려 있으면 선택 프레임을 만든다. 기존 선택이 있고 META 키를 누른 경우는 기존 선택을 지우지 않고 반환한다. | [DiagramListener.java:31–53](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/DiagramListener.java#L31-L53) |
| `DragPending` | 요소에서 포인터 이동 시작 | 별도의 픽셀 임계값은 없다. 첫 `mouseDragged`에서 그리드 기준 delta 및 stick 대상 목록만 캡처한다. 다음 `mouseDragged`에서 delta가 0이 아니면 명령을 실행한다. 따라서 첫 드래그 이벤트는 위치 변경을 실행하지 않는다. | [UniversalListener.java:89–112](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/UniversalListener.java#L89-L112), [GridElementListener.java:259–281](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GridElementListener.java#L259-L281) |
| `RubberBand` | META 키 라쏘 이동 | 요소 위 시작은 클릭 오동작을 막는 2px 허용 사각형을 벗어나야 라쏘로 전환한다. 이때 처음 클릭한 요소 선택을 지우고, 놓을 때 프레임에 완전히 들어간 요소를 선택한다. | [GridElementListener.java:59–60,233–250](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GridElementListener.java#L59-L60), [UniversalListener.java:64–76](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/UniversalListener.java#L64-L76) |
| `Dragging` | 요소 위 포인터 이동 | 시작 시 선택 목록과 연결점 목록을 고정하고, 이후 이벤트마다 스냅된 delta를 `Macro`로 실행한다. 드래그 중 새로 가까워진 관계를 추가로 끌어들이지 않는다. | [GridElementListener.java:259–298,320–341](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GridElementListener.java#L259-L298), [Stickables.java:41–58](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/sticking/Stickables.java#L41-L58) |
| `Panning` | 요소 위 가운데 버튼 | 모든 요소를 움직이는 `dragDiagram` 경로를 쓴다. | [GridElementListener.java:147–153](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GridElementListener.java#L147-L153), [UniversalListener.java:131–149](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/UniversalListener.java#L131-L149) |
| `Release` | 버튼 놓음 | 실제 드래그였으면 `MoveEnd`를 실행한다. 새 관계는 여기서 직선화된 중간점을 정리한다. 선택·드래그 상태를 초기화하고 패널/스크롤바를 갱신한다. | [GridElementListener.java:202–231](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GridElementListener.java#L202-L231), [MoveEnd.java:14–18](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/command/MoveEnd.java#L14-L18), [Relation.java:115–121](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/Relation.java#L115-L121) |

### 1.2 관계 내부 hit 우선순위와 커서

| 판정 순서 | 조건(새 `Relation`) | 행위/커서 | 기본 줌 수치와 줌 반영 |
|---:|---|---|---|
| 1 | 중앙 `drag box` | 전체 관계 이동, `MOVE` | 12×12 기본 px |
| 2 | 관계점 선택 사각형 | 그 점 이동, `HAND` | 반경 상수 10인 20×20 기본 px 사각형 |
| 3 | 관계선분과 거리 < 임계값 | 선분을 끌면 새 꺾임점 생성, `CROSS` | 선분 거리 5 기본 px 미만 |
| 4 | 위 항목 아님 | 무동작/기본 커서 | — |

관계점 hit는 drag-box보다 우선하지 않는다. 줌 좌표로 환산해 검사하므로 위 치수는 화면상 대략 `값 × g/10` px다. [RelationPointHandler.java:33–46,54–78,80–92](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/helper/RelationPointHandler.java#L33-L46), [RelationPoint.java:6–35](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/helper/RelationPoint.java#L6-L35), [RelationPointHandlerUtils.java:33–40](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/helper/RelationPointHandlerUtils.java#L33-L40), [RelationPointConstants.java:3–8](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/helper/RelationPointConstants.java#L3-L8), [Relation.java:168–185](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/Relation.java#L168-L185)

## 2. hit testing·레이어·커서

| 항목 | 원본 규칙 |
|---|---|
| 요소 대 관계선 | 각 Swing 요소의 `contains`가 현재 포인터가 그리드 요소의 선택 가능 지점인지 검사한다. 새 관계는 사각형 전체가 아니라 관계점/drag box/선분에서만 hit된다. 겹침 검사도 선택 가능 지점을 사용한다. | [ComponentSwing.java:56–79](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/element/ComponentSwing.java#L56-L79), [Relation.java:123–133](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/Relation.java#L123-L133) |
| 겹치는 요소 z-order | 더 높은 `layer`가 아래 레이어를 덮고, 새 관계 기본 layer는 1, 일반 요소는 0이다. 같은 레이어 겹침은 작은 컴포넌트를 우선 선택한다. 이미 단독 선택된 관계는 겹친 관계 사이에서 선택을 유지하는 예외가 있다. | [LayerFacet.java:13–20](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/facet/common/LayerFacet.java#L13-L20), [ElementUtils.java:24–68](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/element/ElementUtils.java#L24-L68) |
| Swing 계층 | 화면 그리기 전 요소의 UMLet layer가 Swing layer와 다르면 갱신한다. 더 높은 layer가 앞에 그려진다. | [DrawPanel.java:502–516](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DrawPanel.java#L502-L516), [LayerFacet.java:17–20](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/facet/common/LayerFacet.java#L17-L20) |
| 노드 resize border | 요소 로컬 좌표에서 왼쪽/위 0–5px, 오른쪽/아래 마지막 5px. `NORESIZE`와 `AUTORESIZE`는 수동 resize 불가. 안쪽 hit는 손 커서, resize 방향은 N/NE/E/SE/S/SW/W/NW 커서다. | [NewGridElement.java:219–244,532–569](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/NewGridElement.java#L219-L244), [GridElementListener.java:103–117](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GridElementListener.java#L103-L117) |
| 겹침 동률 | 같은 layer에 크기도 같은 hit 가능 요소가 겹친 경우는 선택 순서가 `DrawPanel` 리스트/ Swing 컴포넌트 검사 순서에 영향을 받는다. **확인 필요:** 동률의 안정적 순서를 원본이 보장하는지 실기 테스트가 필요하다. | [ElementUtils.java:32–68](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/element/ElementUtils.java#L32-L68), [DrawPanel.java:214–239](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DrawPanel.java#L214-L239) |

## 3. 선택

| 제스처/명령 | 동작 |
|---|---|
| 일반 클릭 | 아직 선택 안 된 요소면 기존 선택을 대체한다. 이미 선택된 요소를 누르면 다중 선택을 유지하며 해당 요소를 우세 요소(dominant)로 갱신한다. |
| Ctrl/Cmd 클릭 | 요소를 토글한다. 선택/해제는 `group=`으로 묶인 구성원 전체에 확장된다. META 키 클릭은 동시에 라쏘 시작 후보지만, 실제 드래그로 전환하지 않으면 토글 클릭이다. |
| 빈 캔버스 클릭 | 선택을 해제한다. 단, 기존 선택이 있고 Ctrl/Cmd를 누른 경우는 해제하지 않는다. |
| 라쏘 | 선택 프레임에 완전히 포함되는 요소를 추가한다. 요소가 그룹의 일부면 프레임 밖의 그룹 구성원도 함께 선택된다. 새 요소의 범위 판정은 요소 사각형 포함이다. |
| Select All | 현재 DrawPanel의 모든 요소를 선택한다. 선택 함수가 그룹 확장을 하므로 같은 그룹은 함께 남는다. |
| Group / Ungroup | 선택 요소에 새 `group=` ID를 넣거나 제거하는 명령이다. 그룹된 요소 중 하나를 선택·해제하면 같은 ID의 전체가 함께 반영된다. |
| 시퀀스 다이어그램 | 참여자 머리 상자, 생명선, 활성 막대의 패널 텍스트에 `group=seq-<이름>`이 붙어 같은 그룹으로 움직인다. 이름에 공백이 있으면 그룹을 붙이지 않는다. 메시지/노트는 이 규칙으로 그룹되지 않는다. |

선택 확장·라쏘 범위는 [Selector.java:20–65,86–105](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/Selector.java#L20-L65), [SelectorOld.java:65–103](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/SelectorOld.java#L65-L103), [NewGridElement.java:218–221](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/NewGridElement.java#L218-L221)에 있다. 시퀀스 그룹은 [SequenceDiagramConverter.java:140–155](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/sequence/SequenceDiagramConverter.java#L140-L155), [PanelText.java:21–31](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/sequence/PanelText.java#L21-L31)에 있다.

## 4. 노드 드래그와 “자석” 연결

| 규칙 | 원본 동작 |
|---|---|
| 그리드 스냅 | `mouseDragged`의 이전/현재 포인터 좌표를 `g * ((좌표 - g/2) / g)`로 양자화하고, 차이만 이동한다. 일반 노드 드래그는 매 이벤트마다 `g`의 배수만큼 움직인다. 요소 및 크기 줌도 같은 g를 쓴다. Java 정수 나눗셈은 0 방향 절삭이다. |
| 첫 이동·선택 고정 | 첫 드래그 이벤트에서는 선택 요소 목록 및 연결점 후보를 캡처하고 실행하지 않는다. 이후에도 시작 당시의 선택·연결점만 사용한다. 다중 선택은 선택 목록 snapshot 전체를 한 macro로 이동한다. |
| 붙을 관계 수집 | 스티킹 활성 상태(Shift 미누름)에서 선택된 요소를 제외한 새 관계들을 스캔한다. 요소의 스티킹 다각형 선분과 관계의 stickable 점 거리가 **9 기본 줌 px 미만**이면 처음에 연결된 것으로 캡처한다. 새 관계의 stickable 점은 끝점 인덱스 0과 마지막뿐이다. |
| 이동 중 붙은 끝점 | 캡처된 관계점 인덱스만 움직인다. 노드의 이전/새 스티킹 다각형에서 바뀐 선분을 찾아 가까운 이전 선분을 대응시키고, 노드가 이동하면 선분 delta를 끝점에 반영한다. 이동 경로 도중 새로 근접한 관계를 추가로 붙이지 않는다. |
| Resize 중 끝점 | 새 관계도 resize 동안 stickable 점을 보정한다. 이전/새 다각형의 변 길이가 변하면 끝점이 새 선분을 벗어날 경우 새 선분의 가까운 끝으로 이동시킨다. 구형 관계용 코드 경로는 resize 시 스티킹을 끈다. |
| 선택/이동의 분리 | 관계는 노드를 선택했다고 자동 선택 목록에 들어가지 않는다. 붙은 끝점만 노드와 함께 움직이고, 관계는 선택되지 않은 채로 남는다. 관계도 선택해 다중 드래그할 때는 `getStickables`에서 제외해 관계 자체 이동과 노드에 딸린 관계점 처리를 중복하지 않는다. |
| 붙지 않은 관계 | 시작 때 9px 안에 들어오지 않은 끝점은 노드 이동/resize로 움직이지 않는다. |
| Shift | Shift가 눌린 동안 전체 스티킹을 끈다. 대각선 resize에서는 드래그 방향에 따라 `diffX`와 `diffY`를 동일하게 만든다(기존 종횡비 보장은 아님). 키를 놓으면 스티킹을 다시 켠다. |

구현 근거: 좌표 스냅 [UniversalListener.java:100–112](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/UniversalListener.java#L100-L112); 선택 snapshot 및 첫 명령 [GridElementListener.java:259–298](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GridElementListener.java#L259-L298); 연결점 후보 [GridElementListener.java:284–298](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GridElementListener.java#L284-L298), [DrawPanel.java:222–229](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DrawPanel.java#L222-L229), [Stickables.java:23–39](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/sticking/Stickables.java#L23-L39); 끝점 이동과 보정 [Stickables.java:41–68,85–158](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/sticking/Stickables.java#L41-L68), [NewGridElement.java:398–469](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/NewGridElement.java#L398-L469), [RelationPointList.java:179–181](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/helper/RelationPointList.java#L179-L181); Shift 처리 [GUIListener.java:22–25,98–103](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GUIListener.java#L22-L25), [NewGridElement.java:408–459](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/NewGridElement.java#L408-L459).

> **확인 필요(줌 단위):** 연결 후보 검사 상수는 `DEFAULT_GRID_SIZE - 1`(100% 좌표에서 9px)이지만, 스티킹 변경 적용 쪽은 `getGridSize()`를 최대거리로 받는다. 다각형은 기본 줌 좌표다. 정확히 붙은 끝점은 영향이 없지만, resize 중 어느 선분 변화를 대응할지에 대한 비정상/근접 입력 결과는 줌별 테스트로 확인해야 한다. [Stickables.java:23–39,41–58](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/sticking/Stickables.java#L23-L39), [NewGridElement.java:255–262,464–468](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/NewGridElement.java#L255-L262)

## 5. Resize

| 항목 | 규칙 |
|---|---|
| 방향 | 마우스가 좌/우 5px band면 LEFT/RIGHT, 위/아래 5px면 UP/DOWN. 모서리에서는 두 방향이 결합된다. `NORESIZE`·`AUTORESIZE`는 band를 만들지 않는다. |
| 최소 크기 | 각 축 최소 `2*g` 현재 px(기본 100%에서 20px). 왼쪽/위쪽 resize로 최소보다 작아지면 해당 축의 위치·크기 변경을 거부한다. 오른쪽/아래쪽은 최소에서 멈춘다. |
| 이동 delta | resize는 방향별 `x/y/w/h` 변화를 그리드 단위로 정량화한다. Shift+대각 resize는 드래그 방향/축 중 큰 이동에 맞춰 `diffX`와 `diffY`를 같게 한다. 이는 원본 주석의 “Proportional Resize” 처리지만, 기존 폭:높이 비율을 계산·보존하는 공식은 아니다. |
| 연결 끝점 | resize 시작 시 캡처된 관계 끝점은 변한 스티킹 다각형에 맞춰 이동한다. 노드 이동과 같은 연결점을 쓰되 새 관계는 이 경로에서 유지된다. |

근거: [NewGridElement.java:224–244,408–459,481–498](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/NewGridElement.java#L224-L244), [GridElementListener.java:268–275](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GridElementListener.java#L268-L275), [OldResize.java:71–99,146–162](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/command/OldResize.java#L71-L99).

## 6. 관계 편집

| 동작 | 새 Relation 동작 |
|---|---|
| 끝점/중간점 드래그 | 관계점 hit 영역은 모두 동일한 20×20 기본 줌 사각형이다. 점의 인덱스를 캡처하고, 이후 커서가 다른 점 위로 가도 같은 점을 계속 끈다. 끝점도 특별한 detach 상태 없이 보통 관계점처럼 이동한다. |
| 끝점의 노드 붙이기 | 포인터를 다른 노드 위에 놓았다고 관계의 의미상 `from/to`가 바뀌지 않는다. 마우스를 놓으면 앱의 `RelationRoute.of`가 기존 `from/to` 상자에서 가장 가까운 변과 그 변의 clamp된 offset을 계산한다. 저장된 경로를 다시 그리거나, 쓰지 못한 경로를 다시 붙일 때 끝점이 변으로 간다. 변이 같은 거리면 TOP→BOTTOM→LEFT→RIGHT 순이다. 드래그 중 실시간으로 노드에 붙는 별도 상태는 없다. |
| 선분 드래그로 bend 생성 | 선에서 5 기본 px 미만인 곳을 잡으면 선분 시작점 다음에 grid에 맞춘 새 점을 삽입하고 같은 드래그에서 이동한다. 새 점의 인덱스는 이후 이벤트까지 고정한다. |
| 점 제거 | 놓을 때 2개보다 많은 관계점의 모든 내부점을 검사한다. 이웃 두 점을 잇는 직선으로부터 거리 <5 기본 px인 내부점을 제거하고 인덱스를 다시 만든다. |
| 전체 관계 이동 | 선의 길이 중간에 놓인 12×12 기본 줌 drag box를 끌면 관계 요소 전체의 위치를 옮긴다. |
| 관계 텍스트 | 현재 새 관계의 hit 상태는 `DRAG_BOX`, `RELATION_POINT`, `LINE`, `NOTHING`뿐이고 별도 label/text hit 상태가 없다. 따라서 관계 라벨만 직접 끄는 동작은 이 경로에서 확인되지 않는다. **확인 필요:** legacy 관계 라벨/특정 facet별 텍스트 위치 편집과 혼동되지 않도록 제품 수용 테스트에서 확인한다. |

근거: 새 관계의 drag 및 끝점 목록 [Relation.java:88–102,104–145](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/Relation.java#L88-L102), [RelationPointHandler.java:54–78,94–120](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/helper/RelationPointHandler.java#L54-L78); 선 삽입/제거 [RelationPointList.java:34–58,109–134,155–187](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/helper/RelationPointList.java#L34-L58); 노드 변 anchor [RelationRoute.java:87–145,147–169](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/classdiagram/RelationRoute.java#L87-L145), [DiagramApplier.java:783–814,925–953](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L783-L814).

### 구형 관계 경로와의 차이

`DiagramApplier`는 `ElementSpec`을 `ElementFactorySwing.create`로 만들고, `DiagramHandler`는 구형 `com.baselet.element.old.element.Relation`만 `OldRelationListener`에 연결한다. 따라서 Mermaid가 생성하는 새 관계는 위의 새 관계 처리가 기준이며, `OldRelationListener` 동작은 구형 UXF 요소/호환 경로다. 구형 리스너는 관계점 반경 15×zoom, 경로 중간의 whole-line drag box 12×zoom을 쓴다. 선분에 점을 삽입할 때는 `distance(p,a)+distance(p,b) < distance(a,b)+5`를 사용하고, 같은 근사 조건으로 직선상 내부점을 놓을 때 제거한다(이는 새 관계의 `<5` 직선 거리 검사와 다르다). 모든 점이 한 위치가 되면 마지막 이동을 undo하고 관계를 제거한다. [DiagramApplier.java:355–365](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L355-L365), [DiagramHandler.java:262–275](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DiagramHandler.java#L262-L275), [OldRelationListener.java:118–161,184–244](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/OldRelationListener.java#L118-L161), [old Relation.java:644–678](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/element/old/element/Relation.java#L644-L678).

## 7. 키보드·확대·이동

| 입력 | 현재 동작 |
|---|---|
| ↑ ↓ ← → | 선택 요소를 현재 `g` 한 칸 이동한다. 선택이 없으면 DrawPanel의 모든 요소를 한 칸 이동한다. Macro 명령이며 빈 선택/빈 다이어그램은 아무것도 하지 않는다. |
| Delete / Backspace | 선택된 요소를 삭제한다. Windows/Linux는 두 키, macOS는 보이는 가속키가 Backspace다. |
| Ctrl/Cmd+C, X, V, A | Copy, Cut, Paste, Select All. 선택 없이 Copy는 전체 다이어그램 복사. Paste는 화면에 보이는 위치 및 UMLet의 paste displacement를 반영한다. |
| Ctrl/Cmd+G, U | Group / Ungroup 선택 명령. Group은 선택 항목이 2개 이상일 때, Ungroup은 선택 그룹 속성을 제거한다. |
| Ctrl/Cmd+Z, Y | 캔버스 undo/redo 메뉴 가속키. 코드 편집창이 포커스면 별도의 코드 `UndoManager`가 Z, Shift+Z, Y를 처리한다. |
| `+`, `-` | grid size를 1 증가/감소(10% 단위). 범위는 1–20. 주석에는 Ctrl +/-라고 적혀 있지만 `GUIListener`의 실제 분기는 Ctrl을 검사하지 않고 `+/-` 키 자체를 검사한다. |
| Cut | 선택된 요소만 클립보드로 복사한 뒤 제거하고, 선택이 없으면 아무것도 자르지 않는다. Cut undo는 원래 줌/원점 좌표에 요소를 복원하고 다시 선택한다. |
| Ctrl/Cmd + 휠 | 한 wheel notch마다 grid size를 `g - wheelRotation`으로 바꾸고 현재 마우스 포인터 위치를 줌 중심으로 유지한다. |
| 휠 / Shift+휠 | 일반 휠은 세로, Shift+휠은 가로 스크롤바를 이동한다. scrollbar unit increment는 50px다. |
| 빈 캔버스 드래그 | `DiagramListener.dragDiagram`이 캔버스 내 모든 요소에 같은 delta를 적용한다. viewport/scrollbar를 끄는 패닝이 아니라 콘텐츠 전체를 이동한다. |
| 요소 위 가운데 버튼 드래그 | 위와 같이 모든 요소를 움직인다. 스크롤바/휠 스크롤과는 별개다. |

근거: [GUIListener.java:19–103](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GUIListener.java#L19-L103), [MenuFactorySwing.java:194–233](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/menu/MenuFactorySwing.java#L194-L233), [Copy.java:9–27](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/command/Copy.java#L9-L27), [Cut.java:19–65](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/command/Cut.java#L19-L65), [Paste.java:25–98](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/command/Paste.java#L25-L98), [DrawPanel.java:79–88,598–602](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DrawPanel.java#L79-L88), [DiagramListener.java:63–85](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/DiagramListener.java#L63-L85), [UniversalListener.java:131–149](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/UniversalListener.java#L131-L149), [CodeEditorPanel.java:122–147,175–192](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/CodeEditorPanel.java#L122-L147).

## 8. 우클릭 메뉴

| 위치/메뉴 | 항목과 조건 |
|---|---|
| 빈 캔버스 | Paste, Standalone 확장 메뉴의 New/Open/Close/Recent/UXF 저장, Export, Mail, Print. |
| 요소 또는 관계 | 우클릭 요소가 선택되어 있지 않으면 먼저 그 요소만 선택하고, dominant로 지정한다. Delete/Copy/Cut, Group(2개 미만이면 비활성), Ungroup(해당 요소에 `group=` 없으면 비활성), Set foreground, Set background, Align(Left/Right/Top/Bottom; 2개 미만이면 비활성), Layer Down/Up. Link가 있으면 Open Link, 커스텀 요소면 Edit Selected도 추가된다. |
| Standalone 추가 | `글자 크기`: 10, 12, 14(기본), 16, 18, 20, 24, 28, 32. 14 선택은 `fontsize=` 설정을 지운다. `선 자동 경로로`: 선택된 생성 관계 중 코드에 `%% @route`가 있는 선에만 활성화되고 해당 주석을 지운다. |
| 관계 색/글자 크기 주의 | 색 메뉴는 `default`와 현재 테마의 predefined color 목록을 제공한다. 색 메뉴와 글자 크기 메뉴는 선택 요소 전체에 명령으로 적용된다. 현재 Mermaid sync의 스타일 snapshot은 클래스/참여자 상자와 시퀀스 스타일 대상 중심이다. 관계 글자색·글자크기는 같은 탭의 같은 관계 ID에는 재적용 시 보존되지만, `reportStyles`가 관계 속성을 `%%` 주석으로 쓰지는 않는다. 따라서 관계 속성은 Canvas-only 편집으로 취급된다. |

근거: [DiagramPopupMenu.java:11–43](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DiagramPopupMenu.java#L11-L43), [GridElementListener.java:120–132,134–160](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GridElementListener.java#L120-L132), [BaseGUI.java:72–119](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/BaseGUI.java#L72-L119), [StandaloneGUI.java:355–367](../../_ref/easy-uml/umlet-standalone/src/main/java/com/baselet/standalone/gui/StandaloneGUI.java#L355-L367), [MenuFactorySwing.java:281–314](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/menu/MenuFactorySwing.java#L281-L314), [FontSizeMenu.java:23–52,60–83](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/FontSizeMenu.java#L23-L52), [RouteMenu.java:12–35](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/RouteMenu.java#L12-L35), [DiagramApplier.java:337–395,620–633,685–705](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L337-L395).

## 9. Mermaid 역방향 동기화·Undo/Redo

### 9.1 쓰기 시점과 순서

| 발생 조건 | 정확한 시점·작업 순서 | 코드 결과 |
|---|---|---|
| 생성 요소 위 마우스 드래그 후 놓기 | 앱 `MoveListener`는 생성 요소의 mouse down/up을 추적한다. UMLet 쪽 `MoveEnd`/`dragEnd`가 끝난 뒤 `SwingUtilities.invokeLater`에서 순서대로 **`reportStyles()` → `reportRoutes(source)` → `reportMoves()`** 실행, 마지막에 `seenPositions` 갱신한다. | 상자 크기/색/글자크기, 관계 경로, 상자 위치를 서로 다른 writer로 반영한다. 상자 이동만은 `class:`/`participant:` 요소의 위치만 저장한다. |
| 명령 실행·Undo·Redo(마우스를 누르고 있지 않음) | Controller의 command listener가 즉시 `absorbWholeMove()` 후 EDT 다음 차례에 `reportStyles()` → `reportRoutes(null)`를 실행한다. **이 callback은 `reportMoves()`를 호출하지 않는다.** | 메뉴 색/글자 크기·Undo/Redo는 스타일/관계 경로 조사 대상. 화살표키/비마우스 이동은 즉시 `@layout`을 쓰지 않고 저장 시 pin 경로에서 위치가 기록될 수 있다. |
| 파일 저장 전 위치 pin | `pinBoxPositions`: 먼저 `CanvasStyles.write`(스타일), 다음 `CanvasMoves.writeAll`(위치), 마지막 `RouteComments.writeAll`(경로). 캔버스를 다시 그리지 않고 기준값만 갱신한다. | 저장 시 클래스/참여자 모든 위치와 아직 적지 않은 크기/색/글자, 경로가 들어간다. |
| Mermaid 코드 변경 | 코드 DocumentListener가 파싱 요청. 성공 결과의 `DiagramApplier.apply`가 요소를 다시 만들고 undo 기록을 비운다. | 코드 변경은 좌표·style·route 주석을 다시 캔버스에 반영한다. |

마우스 순서는 [DiagramApplier.java:247–265](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L247-L265) 및 [GridElementListener.java:202–231](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GridElementListener.java#L202-L231) / [MoveEnd.java:14–18](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/command/MoveEnd.java#L14-L18); command listener는 [DiagramApplier.java:127–168](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L127-L168); save pin은 [CodeEditorPanel.java:680–739](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/CodeEditorPanel.java#L680-L739); reapply 및 history reset은 [DiagramApplier.java:278–419](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L278-L419)에 있다.

| 편집 종류 | 코드 표기/한계 |
|---|---|
| 상자 위치 | `%% @layout <이름> <x> <y>`; class/participant 머리 상자 중 이름에 공백이 없는 대상만. 좌표는 줌 100%, 캔버스 origin 보정 절대 왼쪽 위. 현재 화면 local 좌표를 `round(local × 10/g) + origin`으로 환산한다. |
| 크기·글자 크기 | `%% @size`, `%% @font`; 정수 크기/글자 크기만 저장. |
| 클래스 색 | Mermaid `style` 문장으로 기록한다(주석 아님). |
| 시퀀스 색 | `%% @style` 줄로 기록한다. |
| 관계 경로 | `%% @route <관계 ID> <from side:offset> <절대 bend들> <to side:offset>`; null route는 주석 삭제/자동 경로 복귀. 상자를 움직여 붙은 끝점만 움직이는 것은 경로 편집으로 쓰지 않는다. 직접 선을 끌었거나 bend가 달라진 때에만 적는다. |
| 기타 패널 텍스트·생성 요소 밖 편집 | 현재 위의 writer 대상이 아니다. 닫기 전 `hasCanvasOnlyEdits`가 이 차이를 감지할 수 있다. |

근거: [CanvasMoves.java:28–45,48–63,75–104](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/sync/CanvasMoves.java#L28-L45), [LayoutComments.java:62–120](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/sync/LayoutComments.java#L62-L120), [CanvasStyles.java:14–16,136–204,240–309](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/sync/CanvasStyles.java#L136-L204), [RouteComments.java:66–84,87–143](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/sync/RouteComments.java#L66-L84), [DiagramApplier.java:760–814,925–953](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L760-L814), [CodeEditorPanel.java:534–563,871–887](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/CodeEditorPanel.java#L534-L563).

### 9.2 노드 이동인가 전체 캔버스 이동인가

- 빈 DrawPanel 드래그와 요소 위 가운데 버튼 드래그는 UMLet `Move` macro를 만들어 **모든 요소의 좌표를 같은 delta만큼 바꾼다**. 이것은 viewport 스크롤이 아니라 콘텐츠 이동이다. 스크롤바 및 휠은 실제 viewport 위치를 바꾼다. [DiagramListener.java:63–67](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/DiagramListener.java#L63-L67), [UniversalListener.java:131–149](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/UniversalListener.java#L131-L149), [DrawPanel.java:598–602](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DrawPanel.java#L598-L602)
- command listener의 `wholeShift(before, after)`는 이름 집합이 동일하고 비어 있지 않으며 모든 추적 상자에 동일한 non-zero `(dx,dy)`가 있으면 전체 이동으로 판정한다. `shownPositions` 기준도 같이 옮겨 **`@layout` 이동으로 보고하지 않는다**. 해당 비교는 class/participant 이름 상자만 한다. [DiagramApplier.java:198–244](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L198-L244)
- 빈 캔버스 드래그는 생성 요소의 `MoveListener`를 거치지 않으므로 command listener가 wholeShift로 흡수한다. 생성 요소 위 어떤 버튼으로 시작한 드래그든 app listener가 `pressed`를 설정하고 mouse-up에서 `reportMoves()`를 호출한다. 따라서 생성 요소 위 **가운데 버튼 pan도** 화면에서는 전체 이동이지만 `@layout`을 기록한다. ungenerated 요소 위 가운데 버튼은 app listener가 없어 command listener 흡수 경로다. [DiagramApplier.java:157–168](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L157-L168), [DiagramApplier.java:247–265](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L247-L265), [DiagramApplier.java:373–377](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L373-L377), [GridElementListener.java:147–153](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GridElementListener.java#L147-L153), [DiagramApplier.java:1111–1125](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L1111-L1125)
- 왼쪽 버튼으로 생성 요소를 끌면 선택 상자 전부가 같은 delta로 이동했더라도 mouse-up 보고 경로가 바뀐 class/participant를 기록한다. [DiagramApplier.java:247–265,1111–1125](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L247-L265)
- 추적 상자가 하나뿐이면 단독 이동도 “모든 상자가 같은 delta”를 만족해 비마우스 command 경로에서는 pan과 구별 불가하다. 원본도 한 요소뿐일 때 상대 배치만으로 canvas-only move를 구별하지 못한다고 명시한다. [DiagramApplier.java:477–489](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L477-L489), [GUIListener.java:71–87](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GUIListener.java#L71-L87)
- 추적 상자가 하나뿐이면 단독 이동도 “모든 상자가 같은 delta”를 만족해 비마우스 command 경로에서는 pan과 구별 불가하다. 원본도 한 요소뿐일 때 상대 배치만으로 canvas-only move를 구별하지 못한다고 명시한다. [DiagramApplier.java:477–489](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L477-L489), [GUIListener.java:71–87](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GUIListener.java#L71-L87)

### 9.3 Undo/Redo

- UMLet Controller는 새 실행 시 redo tail을 삭제하고 명령 실행 후 cursor를 갱신한다. Undo/redo는 cursor만 이동하며 실행/되돌리기 후 command listeners도 호출한다. [Controller.java:24–78](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/command/Controller.java#L24-L78)
- 드래그 샘플들은 `Macro` 안에서 같은 명령 구조면 merge된다. `Move`는 같은 entity, set-location 모드, stickable map, Shift 상태 등일 때만 mergeable이다. 놓을 때 `MoveEnd`도 macro에 더해져 한 번의 포인터 드래그를 한 undo 단위로 만든다. [Macro.java:19–39,42–86](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/command/Macro.java#L19-L39), [Move.java:134–153](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/command/Move.java#L134-L153), [MoveEnd.java:21–31](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/command/MoveEnd.java#L21-L31)
- `NewGridElement`는 이전/새 사각형, 추가 속성 및 stickable 변경을 undo 정보로 저장하고 zoom 기준으로 undo/redo한다. [NewGridElement.java:464–469,500–524](../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/NewGridElement.java#L464-L469)
- 코드 재파싱으로 캔버스를 다시 그릴 때 `DiagramApplier.apply/clear`가 Controller history를 비운다. 따라서 캔버스 명령 기록과 코드창의 `UndoManager`는 별개이며, 재파싱 뒤에는 코드 undo/redo가 코드 원문을 되돌려 다시 그리는 경로다. 마우스 편집이 쓴 주석도 코드 문서 편집으로 묶여 기록되므로, 재파싱이 끝난 뒤 undo는 캔버스 `Move` inverse가 아니라 해당 코드 변경을 되돌릴 수 있다. [DiagramApplier.java:414–419,470–475,1088–1097](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L414-L419), [CodeEditorPanel.java:77–80,147–148,234–322](../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/CodeEditorPanel.java#L77-L80)
- 메뉴 undo/redo는 우선 캔버스 Controller를 사용하고, 캔버스 기록이 없으면 코드창 undo/redo로 넘어간다. [MenuFactory.java:146–160](../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/menu/MenuFactory.java#L146-L160)

## 10. Rust 구현 메모

| 구현 규칙 | Rust 기준 동작 |
|---|---|
| 입력 snapshot | `PointerMode`에 `pressed_target`, 시작 위치, 현재 선택 ID 목록, resize 방향, 초기 `stickable relation point index`를 저장한다. 포인터 이동 중 target 재탐색으로 선택/연결 목록을 바꾸지 않는다. 첫 drag 이벤트는 snapshot 구성만 하고, 두 번째 이후부터 delta 실행. |
| 좌표/스냅 | 줌은 `g∈[1,20]`, 기본 `10`. 포인터 screen px를 world px로 역변환하고 원본 공식을 복제한다: `snap(p,g)=g*((p-g/2)/g)` (Java/Rust 정수 나눗셈은 0쪽 절삭). 이동 delta=`snap(new)-snap(old)`. 코드 `@layout`는 공백 없는 class/participant 이름에 대해 `round(local*10/g)+origin`으로 100% 절대 좌표로 저장한다. |
| hit test | 먼저 실제 top layer에서 선택 가능 hit를 찾는다. 요소 resize band는 현재 화면 px 5; 새 관계 dragbox 12×12, 점 선택 box 20×20, 선분 폭 거리<5를 기본 줌으로 계산하고 zoom ratio를 반영한다. 관계 hit 순서 `DRAG_BOX > RELATION_POINT > LINE > NOTHING`. |
| 선택/그룹 | 일반 클릭은 단일 선택, Ctrl/Cmd는 토글, Shift는 스티킹 억제(대각 resize 때 `diffX==diffY` 보정 포함), 그룹 선택 함수에서 `group=` closure를 확장한다. 라쏘는 2px tolerance 뒤 실행하고 frame-contained 판정 후 그룹 확장한다. |
| 자석 | 박스의 100% 스티킹 다각형을 만들고 첫 drag 이벤트에서 relation endpoints 0,last만 찾는다. 시작 거리 `< 9` default px인 관계·점 인덱스를 고정한다. 박스 위치/크기 변경 전·후 polygon의 변경 line에 매핑해 해당 끝점만 수정한다. 선택 관계는 후보 목록에서 뺀다. **줌별 대응 거리 단위는 원본과 같이 재현/시험 필요.** |
| resize | edge band 5 현재 screen px, 최소 width/height=`2*g`. LEFT/UP는 크기 한계 미달 시 위치 이동까지 거부, RIGHT/DOWN은 최소에 clamp. Shift+대각선은 원본 diff 비교 수식으로 `diffX==diffY`로 만든다(기존 종횡비를 계산·유지하지는 않음). resize에서도 초기 stickable endpoint map을 재사용한다. |
| 관계 드래그 | press 시 직접 연결 대상을 바꾸지 않는다. 클릭 관계점은 인덱스를 유지하고, 선분 hit면 grid에 맞춘 새 bend를 삽입한 후 이동한다. release에서 관계 전체의 내부점 중 이웃 직선 거리 `<5`인 것을 제거한다. endpoint drop은 원래 `from/to` 박스의 최근접 edge/offset으로 환산한다. |
| 이벤트 순서 | PointerUp에서 관계 `dragEnd` 및 MoveEnd로 geometry를 확정한 뒤 앱 sync를 큐잉한다. 앱의 mouse-release writer 순서는 **styles → routes → layout**. Controller listener는 pan 흡수 후 styles/routes만 예약하고, layout은 마우스 release 또는 save pin에서 쓴다. |
| pan 판별 | 빈 공간/가운데 버튼 드래그는 모든 요소의 동일 delta 이동. viewport scroll은 별도 상태로 둔다. 빈 캔버스 pan은 `wholeShift`로 흡수해 layout comment를 만들지 않는다. 생성 요소 위는 가운데 버튼도 app mouse-release 보고 경로를 거쳐 layout을 쓸 수 있으므로, 입력 시작 요소와 버튼 경로를 분리한다. |
| 코드 동기화 | 명시 지원: `@layout`, `@size`, `@font`, `@route`, 클래스 Mermaid `style`, 시퀀스 `%% @style`. 임의 패널 텍스트 및 관계 글자/색은 자동 code write 대상과 분리하고 canvas-only 변경으로 표시한다. |
| undo history | 각 pointer drag를 하나의 composite command로 축약하고 inverse snapshot에 연결점 변경도 포함한다. 새 command는 redo tail을 폐기한다. 성공한 Mermaid 재적용은 화면 요소를 교체하므로 캔버스 history를 비운다. 코드 undo는 독립된 source history다. |

**Rust 수용 테스트 필수 시나리오:** (1) 박스 드래그 때 시작 순간 붙어 있던 relation endpoint만 함께 이동하고 bend는 고정, (2) 다중 선택의 두 노드에 각각 붙은 양쪽 endpoint가 같은 macro에서 이동, (3) 9px 경계 안/밖과 50/100/200% 줌, (4) resize 각 변/모서리·최소 크기·Shift 때 `diffX==diffY`(기존 종횡비 보장은 아님), (5) line segment에서 bend 생성 및 collinear cleanup, (6) ctrl/cmd toggle·lasso·seq group closure, (7) 빈 캔버스 pan은 `@layout`을 추가하지 않고 생성 요소 mouse-up은 `@layout`을 반영하며 생성 요소 위 middle-button pan도 비교, (8) undo/redo와 code reparse 후 history reset.
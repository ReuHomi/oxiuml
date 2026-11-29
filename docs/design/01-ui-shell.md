# 01. UI 셸 복원 명세

기준: 읽기 전용 원본 `_ref/easy-uml`, main `5a3f233`. 아래 경로는 모두 저장소 루트 상대다. **제품**은 easy-uml에서 추가·변경한 것, **레거시**는 UMLet에서 남은 기능이다. 코드가 정의하지 않은 픽셀 색이나 플랫폼 렌더링은 추측하지 않는다.

## 1. 창과 테마

- 최상위 프레임 제목은 항상 `easy-uml`이다. 파일 이름이나 ` *`는 **창 제목이 아니라 탭 제목**에 붙는다. 최초 위치 `(5,5)`, 크기 `960×750`, 최대화 아님이며 설정이 있으면 복원한다. 근거: `_ref/easy-uml/umlet-standalone/src/main/java/com/baselet/standalone/gui/StandaloneGUIBuilder.java:89-105`, `_ref/easy-uml/umlet-swing/src/main/java/com/baselet/control/config/Config.java:43-52`.
- 창 아이콘은 Program 이름 `UMLet`으로부터 `umlet_logo{16,20,24,32,40,48,64}.png`를 클래스패스에서 불러온다. 파일은 `_ref/easy-uml/umlet-standalone/src/main/resources/umlet_logo16.png` 등이다. 문서용 로고는 `_ref/easy-uml/docs/images/logo.png`, exe용은 `_ref/easy-uml/umlet-standalone/src/exe/img/umlet_logo.png`이며 창 아이콘과 혼동하지 않는다. 근거: `_ref/easy-uml/umlet-standalone/src/main/java/com/baselet/standalone/gui/StandaloneGUIBuilder.java:151-171`, `_ref/easy-uml/umlet-elements/src/main/java/com/baselet/control/enums/Program.java:37-49`. **확인 필요:** 요청의 `umlet-res img` 경로는 이 체크아웃에서 발견하지 못했다. 리소스 디렉터리 목록이나 실제 아이콘 스크린샷으로 확인한다.
- 기본 LAF는 macOS에서 `javax.swing.plaf.metal.MetalLookAndFeel`, 그 밖의 독립 실행은 시스템 LAF. `ui_manager` 설정이 덮어쓰고 Flat Darcula/Flat Light가 선택지로 등록된다. 코드상 최초 설정이 비어 있을 때 초기화 경로는 **확인 필요**: 설정 없는 Windows/macOS 첫 실행 스크린샷과 실제 UIManager 값을 비교한다. 근거: `_ref/easy-uml/umlet-swing/src/main/java/com/baselet/control/config/Config.java:63-80`, `_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/BaseGUI.java:48-60`, `_ref/easy-uml/umlet-swing/src/main/java/com/baselet/control/config/handler/ConfigHandler.java:84-114`.
- 메뉴·탭·일반 라벨은 Swing LAF 기본 글꼴이다. 코드창만 논리 글꼴 `Monospaced`, plain 13pt, 상태 라벨은 기본 글꼴의 11pt 파생형이다. 다이어그램 기본 `SansSerif` 14는 Swing 크롬 글꼴이 아니다. 선택 탭 흰색, tabInsets `(0,4,1,0)`, contentBorderInsets 0. `_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/CodeEditorPanel.java:110-130`, `_ref/easy-uml/umlet-swing/src/main/java/com/baselet/control/config/Config.java:54-59`, `_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/BaseGUI.java:126-130`.

## 2. 배치와 탭

`메뉴바 [File Edit Help | Search: 입력 | Zoom: 콤보 | Mail diagram]` 아래 수평 분할: 왼쪽 Mermaid 코드 패널, 오른쪽 다이어그램 탭/캔버스. 코드 패널은 10px 여백, 세로 간격 8, 제목 `Mermaid 코드`, 스크롤 텍스트 영역, 하단 상태 라벨 순이다. 줌은 메뉴바 오른쪽 편 `Zoom:   ` 다음 80×24 콤보이며 검색이 그 앞이다. `_ref/easy-uml/umlet-standalone/src/main/java/com/baselet/standalone/gui/StandaloneGUIBuilder.java:108-131,174-218`, `_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/CodeEditorPanel.java:110-130`.

- 바깥 분할 `code_split_position` 기본 300, 음수 설정은 300, 0은 접힘을 유지. 에디터 최소폭 220, one-touch, resizeWeight 0. 리사이즈 시 0이 아니면 `max(0,maximumDividerLocation)` 이하, 최소값은 `min(maximum,max(0,minimumDividerLocation))` 이상으로 제한. 변경은 설정에 기록한다. `_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/CodeEditorPanel.java:114-115,925-965`, `_ref/easy-uml/umlet-standalone/src/main/java/com/baselet/standalone/gui/StandaloneGUIBuilder.java:139-148`.
- 내부 `main_split_position` 기본 600이고 초기값은 `max(100, min(창너비-min(코드폭,창너비)-220, 저장값))`. 원래 팔레트/속성 오른쪽 패널과 사용자 정의 편집기는 객체로 생성되지만 탭 패널을 상위 mailSplit의 하단에 다시 붙여 기존 mainSplit을 실제 표시 계층에서 분리한다. 따라서 오른쪽 팔레트·속성은 보이지 않는다. 메일 패널은 처음 숨김. `_ref/easy-uml/umlet-standalone/src/main/java/com/baselet/standalone/gui/StandaloneGUIBuilder.java:115-120`, `_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/BaseGUIBuilder.java:42-65`, `_ref/easy-uml/umlet-swing/src/main/java/com/baselet/control/constants/Constants.java:126`.
- 탭은 스크롤 가능한 JTabbedPane. 새 탭 `new`; UXF는 마지막 확장자를 제거한 이름, MMD는 확장자를 포함한 파일명. 변경 시 탭 이름 뒤에 정확히 ` *`; Mermaid 탭은 코드 변경 또는 MMD에 못 담는 캔버스 편집을 기준으로 하며 줌만으로 별표를 붙이지 않는다. 마지막 탭을 닫으면 새 빈 탭 생성. `_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/io/DiagramFileHandler.java:74-81`, `_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DiagramHandler.java:240-255`, `_ref/easy-uml/umlet-standalone/src/main/java/com/baselet/standalone/gui/StandaloneGUI.java:76-98`, `_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/MermaidFileController.java:268-300`.
- 탭의 X는 17×17, 텍스트와 7px 간격, 검은 선 두 개로 그림, hover 테두리, 툴팁 `close this tab`, 포커스 불가. 탭 누르면 선택·줌 갱신. 탭 우클릭 메뉴는 TabListener에 구현돼 있지 않다(우클릭도 mousePressed 선택); 별도 메뉴를 만들어서는 안 된다. `_ref/easy-uml/umlet-standalone/src/main/java/com/baselet/standalone/gui/TabComponent.java:30-54,71-85,119-155`, `_ref/easy-uml/umlet-standalone/src/main/java/com/baselet/standalone/gui/TabListener.java:37-50`.
- 캔버스 스크롤바는 초기 수평·수직 AS_NEEDED, 이후 그림 범위 계산으로 ALWAYS/NEVER 전환. `_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DrawPanel.java:72-84,436-448`.

### 상태 줄: 원문 보존

정상·입력 중은 공백 한 칸 ` `, UXF는 `.uxf는 코드 없이 그림만 엽니다`. 기타: `파서를 사용할 수 없다`, `파서를 시작하지 못했다: {이유}`, `캔버스 반영 실패: {이유}`, `옮긴 위치를 코드에 적지 못했다: {이유}`, `바꾼 크기·색·글자 크기를 코드에 적지 못했다: {이유}`, `바꾼 선 경로를 코드에 적지 못했다: {이유}`. `_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/CodeEditorPanel.java:364-365,449-465,506-531,543-553,586-591,644-654`, `_ref/easy-uml/umlet-standalone/src/main/java/com/baselet/standalone/gui/StandaloneGUI.java:47-50,183-186`.

문법 오류는 범위가 있으면 `{줄}번째 줄 {0부터 센 칸+1}칸: ` 접두사. EOF면 `코드가 중간에 끝났습니다. ` 추가. 조각·기대어 유무에 따라 `'{조각}' 다음에 {목록}{조사} 와야 합니다.`, `'{조각}' 다음을 이해하지 못했습니다.`, `여기에는 {목록}{조사} 와야 합니다.`, `이 부분을 이해하지 못했습니다.` 중 하나. 예: `2번째 줄 3칸: 'class' 다음에 이름이 와야 합니다.`, `코드가 중간에 끝났습니다. 여기에는 줄바꿈이 와야 합니다.` 기대어는 중복 제거 후 최대 세 개를 ` 또는 `로 잇고 마지막 글자의 한글 받침에 따라 이/가, 비한글이면 이(가). 매핑: ALPHA/NUM/STR/BQUOTE_STR/ACTOR→이름, NEWLINE→줄바꿈, EOF→코드 끝, LINE→'--', DOTTED_LINE→'..', 관계 토큰→`관계 끝 기호(<|, *, o, >, ())`, STRUCT_START/STOP→'{'/'}', 화살표 토큰→`화살표(->> 등)`, TXT→`':' 뒤 글`, end→end, MEMBER→멤버. 미등록은 버림. 기타 오류 `첫 줄은 classDiagram 또는 sequenceDiagram이어야 합니다.`, `파서를 시작하지 못했습니다. Node(22.22.2 이상)가 설치되어 있는지 확인하세요. ({원문})`, `파서가 잠시 멈췄습니다. 다음 입력 때 다시 시작합니다.`, 또는 범위 있으면 `{줄}번째 줄: {원문}`. `_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/parser/ErrorText.java:40-157`.

## 3. 메뉴 전체

표의 `⌘`는 Windows/Linux Ctrl, macOS Cmd를 뜻한다. `—`는 가속키 없음. `|` 행은 구분선. 별도 명시 없으면 메뉴 항목 자체는 선택 요소 유무로 비활성화하지 않는다. 메뉴의 mnemonic과 가속키는 다르다. 출처: `_ref/easy-uml/umlet-standalone/src/main/java/com/baselet/standalone/gui/MenuBuilder.java:42-112`, `_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/menu/MenuFactorySwing.java:80-234,317-350`, `_ref/easy-uml/umlet-elements/src/main/java/com/baselet/control/constants/MenuConstants.java:7-35`.

### File (순서 그대로)

| 항목 | 단축키 | 분류/조건 |
|---|---|---|
| New | ⌘N | 공통 |
| 열기... | ⌘O | 제품: MMD·UXF 공용 |
| MMD로 저장 | ⌘S | 제품 |
| MMD로 다른 이름으로 저장... | ⌘Shift+S | 제품 |
| PNG·JPG로 내보내기... | ⌘E | 제품; 빈 캔버스 클릭 시 오류 대화상자 |
| 구분선 | | |
| Close | ⌘W | 공통 |
| Recent files | — | 레거시, 하위 항목은 1…9, 0 접두사 + 경로, 열 때 갱신 |
| 구분선 | | |
| Generate Class Elements from Files or Directory... | — | 레거시 |
| Generate Class Element Options... | — | 레거시 |
| 구분선 | | |
| UXF로 저장... | — | 레거시 저장의 제품명 변경; 캔버스 요소 있을 때 활성 |
| Export... | — | 레거시, 요소 있을 때 활성; 제품 내보내기에 단축키 양도 |
| Export as... | — | 레거시, 요소 있을 때 활성; 하위 순서 `BMP...`, `EPS...`, `GIF...`, `JPG...`, `PDF...`, `PNG...`, `SVG...` |
| Mail to... | ⌘M | 레거시, 요소 있을 때 활성 |
| 구분선 | | |
| Options... | — | 레거시 |
| 구분선 | | |
| Print... | ⌘P | 레거시, 요소 있을 때 활성 |
| 구분선 | | |
| Exit | — | 레거시 |

형식 순서 `_ref/easy-uml/umlet-swing/src/main/java/com/baselet/control/constants/Constants.java:62`; 비활성 기준 `_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/menu/MenuFactory.java:277-289`.

### Edit

| 순서 | 단축키 | 활성 조건 |
|---|---|---|
| Undo | ⌘Z | 캔버스 또는 코드 undo 가능 |
| Redo | ⌘Y | 캔버스 또는 코드 redo 가능 |
| Delete | Delete (macOS 표시 Backspace; 두 키 바인딩) | 선택 있음 |
| 구분선 | | |
| Select All | ⌘A | 요소 있음 |
| Group | ⌘G | 선택 둘 이상이고 전부 그룹에 속한 상태는 아님 |
| Ungroup | ⌘U | 선택 요소가 모두 그룹에 속함 |
| 구분선 | | |
| Copy | ⌘C | 요소 있음; 선택 없으면 전체 그림 복사 허용 |
| Cut | ⌘X | 선택 있음 |
| Paste | ⌘V | 초기 비활성, 붙여넣기 가능 통지 후 활성 |

선택이 빈 경우 Ungroup을 명시적으로 끄지 않는 코드 경로가 있으므로 위는 의도뿐 아니라 갱신 순서의 영향을 받는다. 캔버스 메뉴 Undo/Redo는 캔버스 기록 우선, 없으면 코드 기록. `_ref/easy-uml/umlet-standalone/src/main/java/com/baselet/standalone/gui/MenuBuilder.java:93-97,144-211`, `_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/menu/MenuFactory.java:146-160`.

### Help 및 컨텍스트

Help 순서: `easy-uml 저장소` → `About easy-uml`, 둘 다 단축키 없음. 저장소 URL은 `https://github.com/ReuHomi/easy-uml`. 메뉴바에는 별도로 `Search:   `, `Zoom:   `, `Mail diagram` 토글(레거시, 요소 없으면 비활성)이 이어진다. `_ref/easy-uml/umlet-standalone/src/main/java/com/baselet/standalone/gui/MenuBuilder.java:99-112,180-190`.

요소 우클릭 순서: 조건부 `Open Link`, `Delete`, `Copy`, `Cut`, `Group`, `Ungroup`, `Set foreground color`, `Set background color`, `Align`(Left, Right, Top, Bottom), `Layer`(to back (layer -1), to front (layer +1)), 이어서 제품 FontSizeMenu·RouteMenu. 색 하위 메뉴는 `default`와 현재 테마 색들. Align은 선택 둘 이상, Layer는 하나 이상, Group은 둘 이상, Ungroup은 클릭 요소에 그룹이 있어야 한다. 사용자 정의 요소 편집 메뉴는 standalone에서 끈다. 상세 제품 하위 메뉴는 **확인 필요**: 선택한 상자/관계의 우클릭 스크린샷과 각각의 메뉴 소스를 대조한다. `_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/BaseGUI.java:68-119`, `_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/menu/MenuFactorySwing.java:281-315`, `_ref/easy-uml/umlet-standalone/src/main/java/com/baselet/standalone/gui/StandaloneGUI.java:57-60,360-366`.

## 4. 코드 편집

JTextArea + JScrollPane, 13pt Monospaced plain, 탭 폭 2. 줄번호·구문 강조 구현 없음; 전경/배경/선택색은 LAF 기본값이므로 고정 RGB를 발명하지 않는다. 코드창 포커스 시 ⌘C/V/X/A 및 ⌘Z, ⌘Shift+Z, ⌘Y는 코드창이 먼저 처리한다. 같은 EDT 작업의 문서 편집은 하나의 CompoundEdit; 탭 전환·파일 로드 시 undo 기록 삭제. 캔버스 업데이트 시 커서는 동일 텍스트 위치를 최대한 유지. `_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/CodeEditorPanel.java:63-80,110-130,150-192,233-267,369-395,543-562,779-810`.

macOS 전용 14개 WHEN_FOCUSED 바인딩 (`Shift`는 대응 범위를 선택):

| 키 | 동작 | 키 | 동작 |
|---|---|---|---|
| Cmd+← | 줄 처음 | Cmd+Shift+← | 줄 처음까지 선택 |
| Cmd+→ | 줄 끝 | Cmd+Shift+→ | 줄 끝까지 선택 |
| Cmd+↑ | 문서 처음 | Cmd+Shift+↑ | 문서 처음까지 선택 |
| Cmd+↓ | 문서 끝 | Cmd+Shift+↓ | 문서 끝까지 선택 |
| Option+← | 이전 단어 | Option+Shift+← | 이전 단어 선택 |
| Option+→ | 다음 단어 | Option+Shift+→ | 다음 단어 선택 |
| Option+Backspace | 이전 단어 삭제 | Option+Delete | 다음 단어 삭제 |

Cmd+Backspace는 별도 바인딩하지 않는다. `_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/CodeEditorPanel.java:194-227`. 숨겨진 속성 패널에 포커스를 옮기지 않는다; 검색 활성화는 검색 필드에 포커스. `_ref/easy-uml/umlet-standalone/src/main/java/com/baselet/standalone/gui/StandaloneGUI.java:309-312,355-358`.

## 5. 파일 선택과 대화상자

- 열기 제목 `열기`, 다중 선택, 전체 파일 없음. 필터 순서·정확한 문자열: `지원하는 파일 (*.mmd, *.uxf)`(기본), `Mermaid 코드 (*.mmd)`, `UMLet 그림 (*.uxf) - 코드 없이 그림만 엽니다`.
- 저장 제목 `Mermaid 코드 저장`, 필터 `Mermaid 코드 (*.mmd)`와 모든 파일, 제안명 현재 MMD 또는 `diagram.mmd`. 이미지 제목 `PNG·JPG로 내보내기`, 필터 `PNG 그림 (*.png)` 기본 및 `JPG 그림 (*.jpg)`(jpg/jpeg), 모든 파일도 제공. 제안명 MMD 기반 `.png` 또는 `diagram.png`; 필터 변경 시 파일명 확장자도 바뀜. 공통 초기 폴더는 `open_file_home`, 선택 폴더를 기억. 다른 기존 파일 덮어쓰기 `파일명이(가) 이미 있습니다.\n바꾸시겠습니까?`, 제목 `easy-uml`, 예/아니요; 현재 MMD에 일반 저장은 재확인 없음. `_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/SwingDialogs.java:22-27,40-111,128-131,158-196`, `_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/MermaidFileController.java:141-163,188-205`.
- 코드 변경 닫기: 제목 `easy-uml`, 버튼 `저장`, `저장 안 함`, `취소`, 기본 저장. 새 탭: `아직 파일로 저장하지 않은 새 다이어그램입니다.\n변경 내용을 저장하시겠습니까?`; 기존 파일: `변경 내용을 {이름}에 저장하시겠습니까?`.
- 캔버스 전용 편집 경고, 버튼 `저장하지 않고 닫기`, `취소`(기본):

```text
{이 새 다이어그램 또는 파일명}에 캔버스에서 직접 바꾼 내용이 있습니다.
(상자의 색·크기, 직접 추가하거나 지운 요소, 선 모양 등)

.mmd 파일에는 Mermaid 코드만 저장되므로 이 내용은 닫으면 사라집니다.

지금 보이는 그림이 필요하면 [취소]를 누른 뒤
File > PNG·JPG로 내보내기(Ctrl+E)로 그림 파일을 저장하세요.
```

코드 저장 질문 후 이 경고를 할 수 있다. UXF 전용 레거시 확인은 제목 `easy-uml - {다이어그램명}`, 본문 `Save changes?`, 플랫폼 기본 Yes/No/Cancel. `_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/SwingDialogs.java:114-145`, `_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/MermaidFileController.java:217-250`, `_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DiagramHandler.java:277-289`.
- 오류 제목 `easy-uml`: `파일을 열 수 없습니다: {파일명}\n{이유}`, `파일을 저장할 수 없습니다: {파일명}\n{이유}`, `내보낼 그림이 없습니다. 먼저 코드를 입력해 그림을 그려 주세요.`, `그림을 내보낼 수 없습니다: {파일명}\n{이유}`. 성공 알림 `열었습니다: {절대경로}`, `저장했습니다: {절대경로}`, `내보냈습니다: {절대경로}`. `_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/MermaidFileController.java:97-118,165-177,188-214`.
- 레거시 UXF 저장 필터 `UMLet 형식`, 기타 내보내기 BMP/EPS/GIF/JPG/PDF/PNG/SVG, 전체 파일 없음; 선택 초기명은 기존 파일명 또는 다이어그램명. 덮어쓰기 제목 `Overwrite File`, 본문 `File already exists! Overwrite?`, Yes/No. `_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/io/DiagramFileHandler.java:61-71,97-129,364-375`.
- About 제목 `About easy-uml`, 회색 1px 둥근 테두리의 HTML, `easy-uml`, `UMLet ${project.version} 기반 · GPL v3`, 빌드 날짜, `Released under the terms of the GNU General Public License`, UMLet 웹/메일. HTML 배경 `#A5C7FF`, sans-serif/arial 12 bold. `_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/menu/AboutDialog.java:22-35`, `_ref/easy-uml/umlet-swing/src/main/resources/about.html:3-32`.

## 6. 설정과 최근 파일

설정 파일명은 제품명이 아니라 `umlet.cfg`, 디렉터리명 `UMLet`: Windows `%LOCALAPPDATA%/UMLet/umlet.cfg`(환경변수 없으면 사용자 홈), macOS `~/Library/Preferences/UMLet/umlet.cfg`, Linux `$XDG_CONFIG_HOME/UMLet/umlet.cfg` 또는 `~/.config/UMLet/umlet.cfg`. 읽기는 `umlet.cfg.path` 시스템 속성 → OS 경로 → 레거시 `~/UMLet/umlet.cfg`; 저장은 OS 경로이고 기존 레거시 삭제. `_ref/easy-uml/umlet-elements/src/main/java/com/baselet/control/enums/Program.java:37-50`, `_ref/easy-uml/umlet-swing/src/main/java/com/baselet/control/util/Path.java:22-95`, `_ref/easy-uml/umlet-swing/src/main/java/com/baselet/control/config/handler/ConfigHandler.java:173-178,284-298`.

전체 키: `program_version`, `properties_panel_fontsize`, `ui_scale`, `export_scale`, `export_dpi`, `default_fontsize`, `default_fontfamily`, `show_stickingpolygon`, `show_grid`, `enable_custom_elements`, `properties_panel_line_wrap`, `properties_panel_line_numbers`, `ui_manager`, `print_padding`, `pdf_export_font`, `pdf_export_font_bold`, `pdf_export_font_italic`, `pdf_export_font_bolditalic`, `last_export_format`, `check_for_updates`, `secure_xml_processing`, `open_file_home`, `save_file_home`, `dev_mode`, `last_used_palette`, `main_split_position`, `code_split_position`, `right_split_position`, `start_maximized`, `mail_split_position`, `program_size`, `program_location`, `recent_files`, `mail_smtp`, `mail_smtp_auth`, `mail_smtp_user`, `mail_smtp_pw_store`, `mail_smtp_pw`, `mail_from`, `mail_to`, `mail_cc`, `mail_bcc`, `mail_xml`, `mail_gif`, `mail_pdf`, `generate_class_package`, `generate_class_fields`, `generate_class_methods`, `generate_class_signatures`, `generate_class_sortings`. 일부 값은 조건부 저장, 최대화일 때 위치·크기를 저장하지 않는다. 최근 파일은 추가 시 최대 10개, 최신 먼저, `|` 구분; 기존 설정 읽기는 addAll이라 임의의 과다 목록을 잘라내지 않는다. `_ref/easy-uml/umlet-swing/src/main/java/com/baselet/control/config/handler/ConfigHandler.java:31-82,183-271`, `_ref/easy-uml/umlet-swing/src/main/java/com/baselet/control/util/RecentlyUsedFilesList.java:15-26,38-40`.

## 7. 시작 상태 및 보존 문자열

인수로 파일을 열지 않는 보통 시작은 빈 코드·빈 캔버스의 `new` 탭이다(예제 코드 자동 삽입 아님). 빈 캔버스 중앙에는 아래 도움말이 나오고 요소가 추가되면 숨는다. 위치는 가로 중앙, 위쪽 최소 25px. `_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/CodeEditorPanel.java:85-99`, `_ref/easy-uml/umlet-swing/src/main/java/com/baselet/control/Main.java:81-99`, `_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/StartUpHelpText.java:150-172`. **확인 필요:** 시작 진입점의 명령행·복구 상황은 빈 탭과 다를 수 있다. 인수 없는 첫 실행 스크린샷으로 확인한다.

제품 문자열은 띄어쓰기·문장부호를 그대로 유지한다(위 메뉴, 상태·대화상자 문자열도 모두 포함):

```text
왼쪽 코드창에 Mermaid 클래스·시퀀스 다이어그램 코드를 쓰면 캔버스에 그려집니다.
캔버스에서 상자를 끌어 옮기면 위치가 코드에 %% @layout 줄로 적힙니다.
오른쪽 클릭: 색, 글자 크기, 정렬, 레이어
Ctrl+S 저장(.mmd) · Ctrl+O 열기 · Ctrl+E PNG·JPG로 내보내기 (Mac은 Cmd)
예시 코드: https://github.com/ReuHomi/easy-uml
```

원본 HTML은 `&#67;trl`, `&#67;md`를 사용해 플랫폼 치환을 피한다. `_ref/easy-uml/umlet-swing/src/main/resources/startuphelp.html:19-26`, `_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/StartUpHelpText.java:127-140`. 실제 LAF별 색상·테두리·한국어 폰트 대체와 DPI 크기는 **확인 필요**: Windows 기본 설정, macOS 기본 설정, Flat Darcula 각각의 첫 실행과 메뉴·파일 대화상자 스크린샷이 필요하다.

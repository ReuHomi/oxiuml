# 02. 렌더링 명세 — easy-uml 원본 재현

기준: 읽기 전용 `_ref/easy-uml`, `main` `5a3f233`, 데스크톱 Java Swing. **브라우저 Mermaid의 그림이 아니라, Mermaid 모델을 easy-uml이 UMLet 요소로 바꿔 Swing에 그린 결과**를 재현한다. 기본 검증 조건은 라이트 테마, 다이어그램 100%, OS 배율 100%, 격자 끔, 미선택이다. 별도 표기 없으면 좌표와 치수는 다이어그램 100% 기준 논리 px, 원점은 좌상단, +x는 오른쪽, +y는 아래다. `baseline`은 글줄의 기준선 y, `trunc`는 0 방향 절삭, `ceilₛ(v)=s·ceil(v/s−10⁻⁹)`는 easy-uml 생성기의 격자 올림이다. 렌더러의 최종 사각형은 생성기의 초기 배치 사각형과 구분한다.

## 1. 공통 화면과 드로잉

- 기본 stroke는 **1.0 px** 실선 `-`. `lw=`는 소수를 받으며 유효 범위 검사는 0–5000, 0이면 stroke를 생략하고 fill은 그대로다. 실선은 Java `BasicStroke(width)` 기본값(square cap, miter join, miter limit 10). `.`는 **8 on / 5 off**, `..`는 **1 on / 2 off**; 두 패턴은 butt cap, miter join/limit 5, phase 0. 일반 요소 `lt=`에는 이중선 `=`/`:`/`::`도 있지만 관계선의 몸통 파서는 `-`/`.`/`..`만 받는다. [FacetConstants.java:5–7](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/control/constants/FacetConstants.java#L5-L7>) · [DrawHandler.java:226–242][draw-style] · [LineWidthFacet.java:13–21](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/facet/common/LineWidthFacet.java#L13-L21>) · [LineType.java:9–14](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/control/enums/LineType.java#L9-L14>) · [Utils.java:90–114][stroke] · [RelationLineTypeFacet.java:49–56][lt-tokens]
- 화면·래스터 출력 모두 도형 AA 켬, 텍스트 AA 켬(명시적 LCD 아님), fractional metrics 켬, alpha/color/rendering quality, dithering 켬, interpolation nearest-neighbor. 시작 안내 HTML만 fractional metrics를 끄고 그린 뒤 다시 켠다. [DrawPanel.java:502–517][panel-paint] · [OutputHandler.java:212–224][export-image] · [Utils.java:118–133][aa] · [StartUpHelpText.java:175–181](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/StartUpHelpText.java#L175-L181>)
- Swing 좌표: 도형의 점·원점은 `p·z+0.5`를 기본으로 한다(`z=g/10`, §5). 쌍 지어진 polyline 좌표는 축별로 `min(p·z+0.5, componentSide−1)`이고 하한 클램프는 없다. rect/ellipse/arc 원점 자체는 클램프하지 않으며 크기는 `min(size·z, componentSide−(origin·z+0.5)−1)`. 따라서 일반 사각형의 100% 중심선은 좌상단 `(0.5,0.5)`, 우하단 `(W−1,H−1)`. `drawLines`는 처음과 끝이 같은 점이면 닫아 **bg fill → fg stroke**, 아니면 stroke만. 사각형·타원 등은 기본 fill 후 stroke. 글은 `+0.5`를 하지 않는다. 요소의 컴포넌트 경계에서도 clip된다. 요청에 언급된 `BaseDrawHandler` 클래스는 이 체크아웃에 없고 이 동작은 공통 `DrawHandler`와 `DrawHandlerSwing`에 있다. [DrawHandler.java:25–42](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/diagram/draw/DrawHandler.java#L25-L42>) · [DrawHandlerSwing.java:43–58][swing-border] · [DrawHandlerSwing.java:92–193][swing-shapes]
- 같은 요소의 드로잉 호출은 당시 스타일을 복사해 큐에 넣고 배경 큐 전체 → 전경 큐 전체로, 각각 호출 순서로 그린다. 이것은 요소의 `layer=`와 다른 층이다. 요소 층은 높은 값이 위, 일반 0 / Relation 1, 같은 층의 기본 추가는 Swing `JLayeredPane`의 해당 층 뒤에 두므로 먼저 추가한 요소가 위다(별도 순서 변경 전). `group=`은 선택/이동용이며 전용 그림은 없다. [DrawHandler.java:45–81][draw-queue1] · [DrawHandler.java:252–267][draw-queue2] · [DrawHandlerSwing.java:157–212][swing-paint] · [LayerFacet.java:13–27][layer] · [DrawPanel.java:502–517][panel-paint] · [DrawPanel.java:573–581](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DrawPanel.java#L573-L581>) · [GroupFacet.java:24–54](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/facet/common/GroupFacet.java#L24-L54>)
- 라이트 기본 fg `#000000/255`, 기본 bg `#ffffff/0`(투명 흰색), 활성 캔버스 `#ffffff`, 비활성 `#ebebeb`; Flat Darcula는 fg `#ffffff/255`, bg `#000000/0`, 실제 캔버스 `#282828`(테마의 document background `#000000`과 다름). 격자 기본 꺼짐. 켜면 `g` 간격(`g=10` at 100%), 처음 선은 `g`, 라이트 `#ebebeb`, 다크 `#464646`, `g=1`이면 안 그림. 배경 격자선은 요소보다 먼저 그린다. PNG/JPG의 배경은 테마와 무관하게 흰색(§6). [ThemeLight.java:9–64][light] · [ThemeDark.java:9–64][dark] · [DrawPanel.java:57–70](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DrawPanel.java#L57-L70>) · [DrawPanel.java:119–136](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DrawPanel.java#L119-L136>) · [DrawPanel.java:460–481][grid-paint] · [Config.java:41–75][config] · [Constants.java:79–96][constants]

### 1.1. 전체 UMLet 이름 색

아래는 테마 원시 테이블의 `RGB / alpha(0–255)`이다. **패널 색 이름으로 사용하면 오른쪽의 기본 alpha가 그대로 쓰이는 것이 아니라 그릴 용도에 맞춰 다시 지정된다.** [Theme.java:11–17, 46–73][theme] · [ThemeLight.java:9–54][light] · [ThemeDark.java:9–54][dark]

| 이름(대소문자 무시) | 라이트 | 다크 |
|---|---|---|
| `red` | `#ff0000 / 255` | `#ff6464 / 255` |
| `green` | `#00ff00 / 255` | `#64ff64 / 255` |
| `blue` | `#0000ff / 255` | `#6464ff / 255` |
| `yellow` | `#ffff00 / 255` | `#ffff64 / 255` |
| `magenta` | `#ff00ff / 255` | 같음 |
| `white` | `#ffffff / 255` | 같음 |
| `black` | `#000000 / 255` | 같음 |
| `orange` | `#ffa500 / 255` | 같음 |
| `cyan` | `#00ffff / 255` | 같음 |
| `dark_gray` | `#464646 / 255` | 같음 |
| `gray` | `#787878 / 255` | 같음 |
| `light_gray` | `#c8c8c8 / 255` | 같음 |
| `pink` | `#ffafaf / 255` | 같음 |
| `transparent`, `none` | `#ffffff / 0` | `#000000 / 0` |

`fg=` 색의 alpha는 255. `bg=` 지정 시 이전 배경이 테마 기본 배경 객체 그 자체면 alpha **125**(약 49% 불투명), 이미 지정된 색/투명도가 있으면 기존 alpha 유지. 코드의 리셋용 인수 `fg`/`bg`는 그 채널을 테마 기본값으로 돌린다. `transparency=t`는 bg만 `trunc(255−2.55t)`로 지정(범위 0–100; 0=불투명, 100=투명), 예: `t=50`이면 127. 그러므로 `bg=none`/`bg=transparent`만 입력하는 것은 일반적으로 완전 투명과 같지 않다. 이름 이외 문자열은 `Integer.decode`의 하위 24비트 RGB; 원시 UMLet `#f9f`는 `#000f9f`. easy-uml 클래스 생성기는 CSS 회색 별칭을 UMLet 이름으로 바꾸고 3자리 hex를 펼치며 `fill→bg`, `stroke→fg`만 변환한다(`stroke-width` 등 무시). `fg`는 선과 글 모두에 사용된다. [DrawHandler.java:137–185][draw-color] · [ColorOwn.java:9–20, 40–46](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/diagram/draw/helper/ColorOwn.java#L9-L46>) · [ColorText.java:12–89](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/classdiagram/ColorText.java#L12-L89>) · [DrawHandlerSwing.java:176–212][swing-paint]

### 1.2. 글꼴·측정·서식

- **그림:** 기본 Java 논리 글꼴 `SansSerif`, 크기 **14**, regular. 우선순위는 요소 `fontsize=` > 문서 `help_text`의 `fontsize=` > 설정 기본값. 문서 `fontfamily=`는 정확히 `SansSerif`, `Serif`, `Monospaced` 중 하나일 때 채택하고 아니면 기존 문서 지정 또는 설정 기본값이 남는다. 초기 도움말 템플릿의 `// fontsize=14` / `// fontfamily=SansSerif`는 주석이라 적용되지 않는다. `help_text`에서 조건에 맞는 첫 줄 사용(`fontsize=` 숫자 또는 소수, 뒤에 공백+설명 허용; `fontfamily=`는 첫 word). 불러오기와 도움말 편집 모두 파서를 호출한다. 요소용 `fontsize=`는 `Double.parseDouble`, 범위 검사 0–5000, 문서 크기에 곱하는 값이 아니라 그 값을 **대체**한다. easy-uml 글자 크기 메뉴의 `14 (기본)`은 명시적 14를 쓰는 대신 `fontsize=` 줄을 지운다. [Config.java:54–75][config] · [FontHandler.java:15–94][font] · [Constants.java:24–30, 96](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/control/constants/Constants.java#L24-L96>) · [HelpPanelChanged.java:24–61](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/command/HelpPanelChanged.java#L24-L61>) · [InputHandler.java:80–88](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/io/InputHandler.java#L80-L88>) · [FontSizeFacet.java:13–24](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/facet/common/FontSizeFacet.java#L13-L24>) · [FontSizeMenu.java:28–36, 60–82](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/FontSizeMenu.java#L28-L82>)
- **UI와 분리:** UMLet 속성/도움말 패널 글꼴은 `Monospaced` plain 11, 패널 표제는 `SansSerif` bold 11(둘 다 설정 크기 사용). 일반 Swing 위젯은 Look & Feel 기본 폰트(Windows 등 기본 시스템 / macOS 기본 Metal)이고 easy-uml Mermaid 편집창은 별도 `Monospaced` plain 13이다. 어떤 것도 그림 `SansSerif`를 UI 글꼴이나 물리 Arial로 단정할 근거가 아니다. [DerivedConfig.java:7–13](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/control/config/DerivedConfig.java#L7-L13>) · [OwnSyntaxPane.java:85–96](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/pane/OwnSyntaxPane.java#L85-L96>) · [Config.java:54–75][config] · [CodeEditorPanel.java:113–128](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/CodeEditorPanel.java#L113-L128>)
- **렌더러 측정:** `T=TextLayout("Hy", plain).getBounds().getHeight()`(글리프 ink의 높이, ascent+descent 아님), `L=T+3`, border→text `B=5`. 텍스트 폭 `w`는 서식 적용 후 `getVisibleAdvance()`(끝 공백 제외); 빈 글은 `(0,0)`으로 측정하고 글리프를 그리지 않는다. `AttributedString`의 FAMILY는 Java Font에서 해석한 family, SIZE는 `double`, WEIGHT/POSTURE/UNDERLINE 전체 줄에 지정. `FontRenderContext(null,true,true)`로 시작하고 실제 paint 뒤 그 Graphics2D의 context를 기억한다. 좌측 앵커는 그대로, 가운데/오른쪽은 각각 `trunc(anchorX−w/2)` / `trunc(anchorX−w)`로 보정하며 `drawString`은 `(float)x,(float)baseline`. 개별 UMLet 요소 줄은 직접 `T+3` 등으로 배치하지만, 한 번의 `print` 호출에 실제 LF로 여러 줄을 넘긴 경우에만 기본 `Graphics2D.getFontMetrics().getHeight()`만큼 다음 y로 이동한다. 레거시 `FontHandler.getDistanceBetweenTexts()`의 `size/4`는 이 신형 요소 줄 간격이 아니다. [DrawHandler.java:88–135, 261–267][draw-metrics] · [DrawHandler.java:310–334][draw-print] · [DrawHandlerSwing.java:74–90, 206–212][swing-measure] · [FontHandler.java:96–170][font-metrics] · [FormattedFont.java:31–44, 59–91][formatted]
- **문자열:** 이스케이프하지 않은 `<<`/`>>`를 `«`/`»`로 바꾸고, `\<<`/`\>>`는 역슬래시를 제거한 ASCII 쌍을 표시한다. 전체 줄 양 끝이 같은 마커이고 내부가 비지 않으면 `_..._`(밑줄), `*...*`(bold), `/.../`(oblique)를 벗긴다. 가능한 한 반복하므로 조합은 되지만 인라인 Markdown 서식은 아니다. 굴림꼴이나 따옴표 문자에 추가 장식은 없다. [StringStyle.java:23–56](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/control/StringStyle.java#L23-L56>) · [FormatLabels.java:3–4](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/control/enums/FormatLabels.java#L3-L4>) · [FormattedFont.java:31–44, 59–91][formatted]
- **생성기 측정은 별도:** `M(line)`은 AWT `SansSerif` 14 / AA+fractional metrics의 `TextLayout.getAdvance()`(**visible** advance 아님), 같은 이스케이프/서식 해석 뒤 plain/bold/italic Font로 측정(밑줄은 폭을 따로 늘리지 않음). `Hₘ=ascent("Hy")+descent("Hy")`, leading 없음. 요소 지정 크기 `f`가 있으면 기본 측정값 `M,Hₘ`에 `f/14`를 곱하는 근사이며, 실제 해당 크기 재측정이나 문서 help 글꼴 추종이 아니다. [DiagramApplier.java:54](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L54>) · [FontTextMeasurer.java:15–41](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/classdiagram/FontTextMeasurer.java#L15-L41>) · [ScaledTextMeasurer.java:8–43](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/classdiagram/ScaledTextMeasurer.java#L8-L43>)

## 2. 요소별 패널 텍스트, 치수 및 경로

### 2.1. 공통 패널 처리

LF로 분해하며 끝 빈 줄 보존. 파서는 그리지 않는 준비 패스에서 텍스트 블록/필요 크기를 산출하고 다시 상태를 초기화해 그림을 만든다. 각 패스에서 first-run 설정들을 처리하고 → 공통 도형 → 남은 줄의 second-run을 적용한다. 각 run은 줄 순서대로 우선순위상 첫 대응 facet이 줄을 소비한 뒤 facet별 후처리를 한다. 따라서 맨 끝 `bg=`, `fg=`, `fontsize=`, `layer=`, `group=`도 첫 글줄부터 효과가 난다. Relation의 `lt=` 및 글은 별도 first-run 후처리다. [NewGridElement.java:90–113][new-text] · [PropertiesParser.java:26–74](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/PropertiesParser.java#L26-L74>) · [Settings.java:41–51, 95–136][facet-settings]

- 기본 X 범위 `(0,W)`에 좌·우 buffer 반영; `LEFT`는 `xL+5`, `CENTER`는 `(xL+xR)/2`, `RIGHT`는 `xR−5`를 앵커로 사용. 첫 줄 baseline은 기본 TOP일 때 `bTop+5+T`; 이후 한 줄마다 `L=T+3`. CENTER는 `max(bTop,T+(H−textBlockHeight)/2+bTop/2)`, BOTTOM은 `max(bTop,T+H−textBlockHeight−T/4)`(`textBlockHeight=준비 패스의 마지막 커서−top buffer`). 자동 크기 모드의 TOP은 `bTop+10+T`, 이후 최소 폭에 10 추가, 높이 커서에서 `T/2`를 감산한 뒤 격자에 맞춰 resize한다. 기본 생성 요소는 이 자동 모드가 아니라 SIMPLE(잘릴 수 있으며 자동 줄 바꿈 없음). 명시적 `style=wordwrap`은 가용폭 `xR−xL−10`에서 줄을 접고 다음 baseline의 높이 제한을 검사한다. [Settings.java:65–80][facet-settings] · [SettingsManualResizeTop.java:9–19](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/settings/SettingsManualResizeTop.java#L9-L19>) · [PropertiesParserState.java:38–98](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/facet/PropertiesParserState.java#L38-L98>) · [TextPrintFacet.java:30–144, 157–170][text-facet] · [NewGridElement.java:372–396](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/NewGridElement.java#L372-L396>)
- `--`: 현재 커서(다음 글의 baseline 후보) `Y`에서 `y=Y−T+2.5`, 양 끝은 `(xL+0.5,y)`/`(xR−1,y)`이고 앞서 명시한 도형 `+0.5`는 추가로 적용한다. 실선으로 그린 후 `Y+=5`; 독립 줄 하나로 취급하지 않고 폰트 높이를 추가하지 않는다. `-`는 현재 선형, `-.`는 dash, `-..`는 dot. Class/Generic은 첫 구분선부터 이후 글이 왼쪽 정렬(단, 명시적으로 설정한 `halign` 우선), Note/Frame은 이 전환을 하지 않는다. Frame의 **첫** `--`는 예외적으로 제목 구간의 종료 표식(§2.4). [SeparatorLineFacet.java:21–55](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/facet/common/SeparatorLineFacet.java#L21-L55>) · [SeparatorLineWithHalignChangeFacet.java:12–16](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/facet/common/SeparatorLineWithHalignChangeFacet.java#L12-L16>) · [Alignment.java:25–36](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/facet/Alignment.java#L25-L36>)

### 2.2. Class

- **입력**(위→아래): annotation 각각 `<<이름>>`, `*표시 이름*`(제네릭이면 `*이름<T>*`), 멤버가 하나라도 있으면 `--`, 필드 줄, `--`, 메서드 줄(한쪽이 비어도 둘 다), 끝에 `bg=…`, `fg=…`, `fontsize=…`가 해당할 때만 붙는다. 멤버 끝의 `$`→밑줄, `*`→기울임; 맨 앞 visibility `+-#~`는 유지, 내부 제네릭 `~…~`→`<…>`; 생성기는 사용자 텍스트의 꺾쇠 쌍을 이스케이프한다. 예상되는 관계 라벨의 기본 색은 클래스 색을 물려받지 않는다. [ClassTextBuilder.java:28–50](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/classdiagram/ClassTextBuilder.java#L28-L50>) · [classdiagram/PanelText.java:21–39, 51–118][class-panel] · [ClassColors.java:36–78](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/classdiagram/ClassColors.java#L36-L78>) · [ClassDiagramConverter.java:94–118, 334–341][class-convert]
- **도형:** 배경 fill과 stroke 사각형 `(0,0,W,H)`는 `TemplateClassFacet`이 그린다. 제목/annotation은 위쪽 가운데, 구분선 이후 멤버는 위쪽 왼쪽(x=5); 기본 `B,T,L` 그대로. Mermaid 생성기는 `template=`나 `type=actclass`를 만들지 않는다. 로컬 UMLet 편집 시 `type=actclass`는 내부 좌우 선을 각 6 px 들여 그리고 buffer에 각 6 px 추가. `template=`는 우상단 점선 상자 폭 `w(text)+12`, 높이 `T+6`, 우측 텍스트 앵커 `W−5`, baseline `templateH−3`, 템플릿 반폭·반높이를 각각 `ceil₁₀`하여 클래스 경로를 깎는다. `{innerclass`/`innerclass}`에는 좌우 5씩, 진입·이탈 세로 4씩과 투명 내부 사각형이 있다. [Class.java:18–36](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/elementnew/uml/Class.java#L18-L36>) · [TemplateClassFacet.java:31–107](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/facet/specific/TemplateClassFacet.java#L31-L107>) · [ActiveClassFacet.java:26–53](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/facet/specific/ActiveClassFacet.java#L26-L53>) · [InnerClassFacet.java:25–69](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/facet/specific/InnerClassFacet.java#L25-L69>)
- **생성 크기:** `n`은 글줄 수(빈 줄 포함, `--`/`bg=`/`fg=`/`fontsize=` 제외), `s`는 `--` 개수, `maxM`은 글줄 폭 최댓값. `W=max(80,ceil₁₀(min(10000,maxM+20)))`, `H=max(30,ceil₁₀(min(10000,5+n(Hₘ+3)+5s−3+5)))`. `@size` 각 변은 `ceil₁₀`하고 10000 cap, 필요치와 큰 쪽 사용. `@size` 없이 이전 상자면 폭은 이전/필요 폭의 큰 쪽, 높이는 새 필요치. 클래스 옆 lollipop이 `k`개면 `H≥20+30(k−1)+20` 추가; 자동 배치 슬롯의 오른쪽에 `ceil₁₀(40+10+M(인터페이스 이름))`의 최댓값을 별도 예약한다. 자동 클래스 배치는 원점 20, 층 안 간격 60, 층 사이 80, 4회 barycenter sweep; 기존 그림에 끼워 넣을 때 새 열 간격 60 및 여유 20. [BoxSizer.java:9–68](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/classdiagram/BoxSizer.java#L9-L68>) · [ClassDiagramConverter.java:94–183, 235–289][class-convert] · [ClassLayouter.java:21–26, 170–241](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/classdiagram/ClassLayouter.java#L21-L241>)

### 2.3. Generic — 시퀀스 머리·몸통·활성 막대

세 종류 모두 Generic 사각형 `(0,0,W,H)` 한 개로 fill/stroke한다. **lifeline은 가운데 점선이 아니라 20 px 폭의 채운 몸통**이다. 헤더의 글은 이름을 bold로 감싸지 않고 TOP/CENTER에 둔다. `symbol=` 수동 지정 시 Generic은 우상단 심벌 경로가 있지만 생성기는 사용하지 않는다. 그룹 이름은 참여자 이름에 whitespace/space 문자가 하나라도 있으면 생략, 그 외 `group=seq-<name>`으로 붙는다. `@style`의 설정은 `bg` 다음 `fg`; 기존 같은 키를 교체하고 없으면 마지막 그룹 줄 앞 또는 끝에 추가한다. [Generic.java:17–39](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/elementnew/uml/Generic.java#L17-L39>) · [sequence/PanelText.java:21–83][seq-panel] · [SequenceDiagramConverter.java:103–155][seq-convert]

| 요소 | 생성 패널 줄 및 bounds |
|---|---|
| 참여자 머리 | `actor`인 경우 `<<actor>>` 먼저, 이후 이스케이프된 label(없거나 비면 name), 필요 시 `fontsize=f`, 마지막 `group`(위 규칙). `W=ceil₂₀(max(80,ceil₁₀(maxM+20)))`, `H후보=max(30,ceil₁₀(nHₘ+10))`. `@size`는 각각 20/10으로 올려 필요치와 최대; 모든 헤더의 `H`는 후보 최댓값. 기본 y=20, 첫 중심 `20+W₀/2`. 인접 초기 중심 간격 `max(160,ceil₁₀((Wᵢ+Wᵢ₊₁)/2+20))`; 메시지 span은 `ceil₁₀(maxM+40)`, self는 이웃까지 `ceil₁₀(maxM+60)` 확보. 측면 note에 이웃 있으면 폭+60, 첫 머리의 왼쪽 note는 첫 중심≥`ceil₁₀(noteW+50)`. 고정/이전 위치는 유지, 끼워 넣는 새 헤더는 가로 여유 40. [ParticipantTextBuilder.java:14–59][header] · [SequenceDiagramConverter.java:103–145][seq-convert] · [SequenceLayouter.java:17–173][seq-layout] |
| lifeline 몸통 | `bg=#e0e0e0`, `group`(해당 시), layer 0. x=`header.x+(header.W−20)/2`, y=`header.y+H`; 폭 20; 공통 끝 y=`max(마지막 커서+20, 가장 낮은 막대 하단+10)`(막대가 없으면 첫 항). 색은 alpha 125이므로 RGB `#e0e0e0` 불투명으로 하드코딩하지 않는다. [SequenceDiagramConverter.java:24–26, 146–155][seq-convert] · [StatementLayout.java:19–81][statement] |
| 활성 막대 | `bg=#ffffff`, `layer=1`, `group`(해당 시), 글 없음. 너비 20, x=`body.x+10·열린 막대 수`, top=마지막 메시지 y(없으면 커서+10), 높이 `max(20,닫힘 y−top)`. 비활성화는 마지막 메시지 y(없으면 top)에 닫고, 미닫힌 막대는 마지막 커서에 닫는다. [StatementLayout.java:103–123, 224–235][statement] |

시퀀스 사용자 글은 `<<`/`>>`를 이스케이프하고 설정 키/`//`/`--`로 시작하는 줄 앞에 공백을, 전체 줄을 감싼 `_`/`*`/`/`에는 줄 끝에 공백을 추가한다. 본문에 입력된 원문을 통째로 설정으로 사용하지 않는다. [sequence/PanelText.java:85–127][seq-panel]

### 2.4. Frame — 시퀀스 블록

- `UMLFrame` 패널은 `escape(블록이름 [라벨])` 다음 `layer=-1`(라벨 없다면 이름만, `par_over→par`, `rect` 미생성). 기본 투명 배경의 외곽 사각형을 먼저 그림. 설정 줄 소비 후 첫 `--` 전까지(없으면 전부)를 **탭 제목**으로 모으고 첫 `--`는 그리지 않는다. 기본 `t=0`(top buffer), `a=xL(h)`(기본 0), `h=t+10+nT`, `c=0.4h`, `u=maxw+1.5c+a`. 탭은 `(u,t)→(u,h−c)→(u−c,h)→(a,h)` 열린 path이며 외곽의 위/왼 변과 합쳐 오각형처럼 보인다. 별도 채우기 없음. 제목 줄 i(0부터)는 `(a+5,t+5+(i+1)T)` 왼쪽, **+3 행간 없음**. 탭 높이를 상단 buffer로 삼고 탭 이후 일반 글을 §2.1대로 놓는다. [Frame.java:23–68](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/elementnew/uml/Frame.java#L23-L68>) · [TextBeforeFirstSeparatorCollectorFacet.java:18–60](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/facet/common/TextBeforeFirstSeparatorCollectorFacet.java#L18-L60>) · [StatementLayout.java:124–178, 197–221][statement]
- 배치: 열린 블록의 합집합 x 범위 `[left,right]`에 대해 `(left−10,top,max(right−left+20,ceil₁₀(제목 maxM+40)),bottom−top)`. 포함 요소가 없다면 모든 헤더, 그것도 없으면 `left=right=20`. 커서는 가장 낮은 헤더 끝+20에서 시작(헤더 없으면 20), 메시지 y=`cursor+20` 후 +40, 블록 시작·분기 y=`cursor+10` 후 +40, 블록 닫힘 y=`cursor+10` 후 +20. 분기 Relation의 초기 bounds `(frame.x−10, divider.y−20, W+20,30)`, 상대점 `(10,20),(W+10,20)`. 패널 `lt=.`와 선택적 `escape([라벨])`의 중앙 텍스트. [StatementLayout.java:53–81, 89–178, 185–221][statement]

### 2.5. Note — 접힌 오른쪽 위 모서리

- 외곽 bg fill/fg stroke 폐경로 `(0,0)→(W−12,0)→(W,12)→(W,H)→(0,H)→(0,0)`. 접힘 내부의 `(W−12,0)→(W−12,12)→(W,12)`는 열린 선으로 배경색 추가 없음. `SettingsText`는 SIMPLE, TOP/LEFT(x=5); 접힘 때문에 별도 텍스트 inset을 늘리지 않는다. Note의 `--`는 §2.1의 분리선(왼쪽 정렬 유지)이다. [Note.java:13–31](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/elementnew/uml/Note.java#L13-L31>) · [SettingsText.java:11–26](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/settings/SettingsText.java#L11-L26>)
- 패널: `<br>`/`<br/>`/`<br />`(대소문자 무시), CRLF/LF를 LF로 펴고 위 시퀀스 이스케이프 적용, `bg=#ffffff`, `layer=1` 추가. `W=max(80,ceil₁₀(maxM+30))`, `H=max(40,ceil₁₀(nHₘ+20))`; **폭 측정은 이스케이프 전**. top=`cursor+10`, 그린 뒤 `cursor+=H+20`. 중심 `c` 몸통 기준: leftOf `x=c−30−W`, rightOf `x=c+30`, over 한 명 `W=ceil₂₀(W)`, `x=c−W/2`; 여러 명은 `span=cmax−cmin+60`, `W=max(W,span)`, `x=cmin−30−trunc((W−span)/20)·10`. [SequenceNote.java:15–100](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/sequence/SequenceNote.java#L15-L100>) · [StatementLayout.java:146–155][statement]

## 3. Relation — 선, 끝 모양, 라벨 및 사각형

### 3.1. 생성기에서 Relation으로

- **클래스:** `lt=<from 기호><몸통><to 기호>`, 이어서 있으면 `m1=...`(from 쪽), `m2=...`(to 쪽), 키 없는 라벨 줄. 끝의 텍스트는 다중성; lollipop 쪽은 `인터페이스 이름` 뒤에 다중성을 공백으로 붙인다. 끝 종류 none=`빈값`, dependency=`<`/`>`, extension=`<<`/`>>`, aggregation=`<<<<`/`>>>>`, composition=`<<<<<`/`>>>>>`, lollipop=`()`/`()`. 모델 solid→`-`, dotted→`.`; 문자 라벨·다중성의 꺾쇠 쌍을 이스케이프. 재생성 시 기존 클래스 관계에 지정했던 `fontsize=`/`fg=`를 보존하는 경로도 있다. [RelationNotation.java:24–65](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/classdiagram/RelationNotation.java#L24-L65>) · [RelationTextBuilder.java:31–52](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/classdiagram/RelationTextBuilder.java#L31-L52>) · [DiagramApplier.java:386–395](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/DiagramApplier.java#L386-L395>)
- **시퀀스:** `lt=` 뒤에 `solid_open:-`, `dotted_open:.`, `solid:->>>`, `dotted:.>>>`, `solid_cross:-x`, `dotted_cross:.x`, `solid_point:->`, `dotted_point:.>`, `bidirectional_solid:<<<->>>`, `bidirectional_dotted:<<<.>>>`; 그 외 `-`. 비지 않은 사용자 메시지는 이스케이프 후 키 없이 추가한다. 메시지 y에서 from→to 순서로 양 몸통의 마주 보는 변 `(body.x 또는 body.x+20,y)`를 잇는다. 초기 bounds=`(min(sx,ex)−10,y−20,abs(sx−ex)+20,30)`. self는 from 몸통 오른쪽부터 `(bx+20,y),(bx+60,y),(bx+60,y+20),(bx+20,y+20)`, 초기 bounds=`(bx+10,y−20,60,50)`. 활성 막대가 있어도 경로의 앵커는 몸통 변이다. [MessageRouter.java:16–105](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/sequence/MessageRouter.java#L16-L105>) · [StatementLayout.java:94–111][statement]
- 클래스 직선의 앵커는 중심 간 직선(평행 여러 선이면 법선으로 `(k−(n−1)/2)·20` 이동, 방향 반전 보정·상자 반경 제한 `min(법선 반투영 폭)−2` 적용)과 **논리** 경계 `(x,y)..(x+W,y+H)`의 교차점을 Java `Math.round`한 점이다. `width−1`은 화면 그리기에서만 사용한다. self: 오른쪽 `r`, 위 `t`, `q=30+20k`일 때 `(r−20,t)→(r−20,t−q)→(r+q,t−q)→(r+q,t+20)→(r,t+20)`. lollipop: `(r,t+20+30k)`와 그 오른쪽 40 px의 점(원은 빈 자리 끝); 수동 클래스 `@route`가 있으면 lollipop 아닌 경우 경로 교체. 클래스 초기 bounds는 점들의 외접 사각형을 사방 10 확장 후 양 끝을 밖으로 10 정렬. [RelationRouter.java:16–181][route] · [ClassDiagramConverter.java:312–342][class-convert]

### 3.2. 몸통 및 화살촉 기하

`lt=`는 **시작 표식 → 몸통 → 끝 표식** 순으로 소모(같은 접두어는 긴 것 먼저). 없으면 화살촉 없는 실선. 시작/끝은 지리적 왼쪽/오른쪽이 아니라 점 배열의 첫/마지막이다. 각 연속 점 쌍에 별개 stroke를 호출하므로 대시 phase는 **구간마다** 0으로 재시작하고 코너를 단일 path join으로 그리지 않는다. 표식이 있으면 해당 구간의 몸통 끝점에서 내부로 1 px 단축; 단 한 구간에 양쪽 표식이 있으면 소스의 `if … else if` 때문에 시작만 단축한다. 몸통을 먼저 그린 뒤 원래 선형(기본 실선)으로 양끝을 그린다. 이때 닫힌 표식의 bg는 현재 bg **RGB의 불투명(alpha 255)** 버전, 채운 표식은 현재 fg로 불투명 fill; selection에서 fg stroke와 글만 바뀌므로 채운 표식의 fill은 기존 색일 수 있다. [RelationLineTypeFacet.java:49–56, 89–122, 146–179][lt-tokens] · [RelationPointHandler.java:149–168][point-paint] · [DrawHandlerSwing.java:176–193][swing-paint]

정의: `E`는 표시할 원래 끝점, `u`는 `E`에서 같은 구간의 반대 점으로 향하는 단위벡터. `A=E+0.5u`. `V(θ)=(cos θ,sin θ)`(y-down); §3.3 구간 각도를 `θ`로 두고 `a=150°`(시작) 또는 `30°`(끝)이면 `B₁=A+13V(θ−a)`, `B₂=A+13V(θ+a)`, `D=E+26cos(30°)u`. 내측 축으로 보면 두 날개 모두 `±30°`이며 `13cos(30°)≈11.258330249`, 두 점 사이 폭은 13. 마름모 뒤 꼭짓점 D는 **A 아닌 E** 기준; 원본은 `A`에서 두 날개의 연결 선분까지 수직 거리의 2배로 이를 구한다. 모든 도형에 §1의 좌표 보정 추가. [Line.java:43–59](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/control/basics/geom/Line.java#L43-L59>) · [RelationDrawer.java:21–30, 77–152][arrows] · [RelationPointConstants.java:5–7][point-constants]

| 시작 / 끝 토큰 | 그릴 경로 / fill |
|---|---|
| `<` / `>` | `B₁→A→B₂` 열린 V, fill 없음 |
| `<<` / `>>` | `B₁→A→B₂→B₁` 삼각형, 불투명 bg(라이트 기본 흰색) |
| `<<<` / `>>>` | 같은 삼각형, fg fill(라이트 기본 검정) |
| `<<<<` / `>>>>` | `B₁→A→B₂→D→B₁` 마름모, 불투명 bg |
| `<<<<<` / `>>>>>` | 같은 마름모, fg fill |
| `x` / `x` | 중심 `E+13u`, 길이 18의 독립 선 두 개(반길이 9), 방향 `u±45°`, fill 없음 |
| `()` / `()` | 중심은 `E`(0.5 내측 오프셋 없음), 반지름 **10**, 불투명 bg fill 후 원 테두리; 겹쳐 들어간 몸통을 원이 덮는다 |

[ArrowEnd.java:72–135, 154–217, 226–244][arrow-end] · [RelationDrawer.java:140–201][arrows]

직접 편집 확장 표식도 같은 드로잉 원리를 사용한다. `o`는 끝에서 안으로 20에 중심, 반지름 5; `(+)`는 `()`에 수평/수직 ±5 십자 추가. 반전 `>`(시작)/`<`(끝)은 꼭짓점 `E+13u`, 화살촉 방향 뒤집기. 측정 표식 `|<`/`>|`는 A에서 직교로 양쪽 10의 바+V, 역방향 첨부 `>o`/`o<`는 작은 원+반전 V, `>|`/`|<`는 반전 측정. 단독 `|`/`||`는 반전 꼭짓점에 양쪽 10 바, 두 번째 바는 반전 이후의 반대 끝(원래 E) 기준 안으로 `13×1.5=19.5`; 소스의 한 polyline 경로를 유지한다. `)` 시작 / `(` 끝 소켓은 열린 180° 호(크기 30×30, 원이 아닌 호), 방향 각각 RIGHT/DOWN/LEFT/UP에서 bbox 좌상단이 `E+(0,−15)/(−15,0)/(−30,−15)/(−15,−30)`이고 Java2D start angle `90/0/−90/−180`이다. `[text]` 끝은 E 중심 높이 20, 폭 `max(20,w₁₂+10)`, 글 크기 12, 왼쪽+5, `E.y+T₁₂/2` baseline; 특수 `^ < > v` 삼각형 반폭/반높이 4, `=`는 수평 변 ±6/y±2 및 가운데 y±6 방향의 면 없는 두 path; `[text]<`/`>[text]` 추가 V는 상자와 구간의 첫 교차점부터. 소켓/텍스트 붙은 상자는 endpoint 최소 bounds도 조정한다. [ArrowEnd.java:32–107, 137–189, 219–244][arrow-end] · [RelationDrawer.java:32–75, 85–127, 154–199][arrows]

### 3.3. 텍스트 좌표

모두 **LEFT** 앵커, 아래 수식 y는 baseline이다. 라벨은 ArrowEnd에 붙은 글이 아니라 Relation 위의 텍스트다. `T`와 `L=T+3`은 §1.2, `w`는 그 줄의 visible advance, i는 0부터, N은 같은 텍스트 블록 줄 수. 방향 판정은 해당 끝을 **향하는** 구간의 벡터로: 소스 각도는 `θ₀=degrees(acos((S.x−E.x)/|S−E|))`, `S.y<E.y`이면 `θ=360°−θ₀`, 아니면 `θ=θ₀`(여기서 S/E는 구간 start/end). 시작 쪽은 `θ>315° 또는 θ<45°: RIGHT; 그 외 θ<135°: DOWN; 그 외 θ<225°: LEFT; 나머지 UP`. 끝 쪽은 그 반대. [Line.java:52–59, 77–96][line-dir] · [LineDescriptionFacet.java:30–35, 104–151][line-text] · [LineDescriptionUtils.java:15–51, 78–129][line-text-coord]

| 분류 | `x, baseline` |
|---|---|
| `m1=`, `m2=` | 시작/끝에서 해당 구간 안쪽으로 **15** 이동한 `Q`(짧아도 거리 클램프 없음). RIGHT: `(Qx−w−5,Qy+(i+1)T+1)`; LEFT/UP: `(Qx+4,Qy+(i+1)T+1)`; DOWN: `(Qx+4,Qy+(i+1−N)T−1)` |
| `r1=`, `r2=` | 위 `m` 위치에서 baseline만 추가 조정: UP `+L`, DOWN `−L`, 좌/우 `−NT−5` |
| 키 없는 라벨, 가로 | `C`=전체 **길이**의 정확히 절반 위치(점 수 중간 아님). `C` 근처 첫 구간이 가로로 분류되면 `(Cx−w/2,Cy+iL−4)`. 여러 줄에서 첫 줄을 위쪽에 두고 아래로 늘어남(전체 블록을 위에 두는 보정 없음) |
| 키 없는 라벨, 세로 | `(Cx+4,Cy+iL−NL/2+L)` |

- 끝 글은 값의 이스케이프되지 않은 리터럴 `\n`을 분리해 `T` 간격을 사용한다. 중앙의 여러 패널 줄은 `L` 간격. 중앙에서 첫 `< ` 또는 끝 ` >`/` ^`/` v`는 각각 `◄`/`►`/`▲`/`▼`로 치환한다. `c=`로 시작한 줄도 중앙으로 분류하지만 이 구현의 중앙 출력은 **접두어를 떼지 않는다**(생성기는 쓰지 않음). `m1pos=`/`m2pos=`/`r1pos=`/`r2pos=`/`cpos=`로 좌표에 정수 `dx,dy`를 더함(각 ±200). `cbase=`는 `l/r/u/d`(서로 반대 방향은 불가, 최대 두 축): 기본 `x=Cx−w/2`, r이면 `Cx+4`, l이면 `Cx−4−w`; 기본 y는 가로/세로 규칙, u이면 `Cy+iL−NL/2`, d이면 `Cy+iL+4+L`; 이후 cpos 적용. [LineDescriptionEnum.java:5–41](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/helper/LineDescriptionEnum.java#L5-L41>) · [LineDescriptionFacet.java:69–156][line-text] · [LineDescriptionUtils.java:62–129][line-text-coord] · [LineDescriptionPositionFacet.java:14–52](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/facet/LineDescriptionPositionFacet.java#L14-L52>) · [LineDescriptionBasePositionFacet.java:17–62](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/facet/LineDescriptionBasePositionFacet.java#L17-L62>) · [SharedUtils.java:155–165](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/control/SharedUtils.java#L155-L165>)
- 중앙 구간 판정은 첫 번째 점부터 순회하며 C까지 선분 거리가 `<5`인 첫 구간을 고른다(기하상 C를 포함하는 구간보다 앞선 구간일 수도 있음). 0길이 전체라면 C는 첫 점이고, 각도/화살촉 쪽 0길이 구간의 나눗셈에는 별도의 방어가 없다. [RelationPointList.java:155–173, 244–250][point-list] · [RelationPointHandler.java:84–91](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/helper/RelationPointHandler.java#L84-L91>) · [GeometricFunctions.java:28–57](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/control/basics/geom/GeometricFunctions.java#L28-L57>)

### 3.4. 실제 bounds와 `additional_attributes`

`x₀;y₀;x₁;y₁;…`는 **Relation 컴포넌트 좌상단에 상대적인 100% 논리 좌표**인 double 쌍이다. 절대점 = `bounds.xy + local`(100%); 화면에서는 `bounds.xy`가 확대된 좌표이고 local만 `z` 적용. 클래스 생성기는 정수, 메시지 생성기는 소수 한 자리로 초기값을 쓰며, Relation은 double을 파싱·직렬화하고 입력 점을 개별 스냅하지 않는다. 초기화/재배치에서 default 각 점 주변 `[-10,−10,20,20]`(몇 끝 표식은 별도 최소 사각형), 그리고 텍스트 공간의 합집합을 사용한다. 글줄 사각형은 `(x,baseline−T,w,T)`의 각 성분을 Java `Math.round`하여 합치고, 각 텍스트 블록은 좌상 내림/우하 올림으로 10 격자에 맞춘 뒤 병합한다. 기하 화살촉 경로 자체의 외접 영역을 전부 계산하는 방식은 아니다. [Relation.java:69–85, 104–113][relation] · [RelationPoint.java:6–35](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/helper/RelationPoint.java#L6-L35>) · [RelationPointList.java:88–106, 183–249][point-list] · [LineDescriptionFacet.java:148–151][line-text] · [Rectangle.java:17–23](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/control/basics/geom/Rectangle.java#L17-L23>)

합집합 `U=(ux,uy,uw,uh)`를 `trunc(U·g/10)`한 뒤(각 성분, 정수 산술) x/y는 `g`로 내림, w/h는 `g`로 올림 **후 우측/아래에 각각 +g**. 이 상대 사각형에 기존 컴포넌트 위치를 더한다. 로컬 점/텍스트 박스에는 따로 논리 격자 기준 `−floor₁₀(ux),−floor₁₀(uy)`를 가한다. 화면 `x/y`를 구할 때 `floor₁₀`과 교환하지 말고 위 순서를 유지한다. 준비 패스에도 bounds를 정규화하고, 실제 패스에서 몸통/끝 표식 좌표 큐 작성과 재계산 → 관계 글 큐 작성과 재계산으로 이어진다. 차이가 눈에 띄는 fixture에서는 이 순서 및 클리핑까지 비교한다. [RelationPointHandlerUtils.java:12–30](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/helper/RelationPointHandlerUtils.java#L12-L30>) · [RelationPointHandler.java:108–115, 199–208][point-paint] · [RelationPointList.java:88–106, 220–241][point-list] · [SharedUtils.java:24–42, 73–88][snap] · [RelationLineTypeFacet.java:96–108, 146–175][lt-tokens] · [LineDescriptionFacet.java:69–96, 154–156][line-text] · [Facet.java:50–58](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/facet/Facet.java#L50-L58>)

## 4. 선택, 호버 및 접착 표시

| 상황 | 원본 표시 |
|---|---|
| 일반 요소 선택 | 본체의 선/글 fg를 라이트 `#0000ff`, 다크 `#9696ff`로 교체, 원래 fill 유지. 그 뒤 전체 컴포넌트 사각형에 파랑 stroke와 `#0000ff/20`(alpha 20/255) fill을 덧그린다. 일반 요소의 모서리에 별도 정사각형 핸들은 없다. Note의 선택 색칠도 접힘 도형이 아닌 **사각형**을 따른다. |
| 선택 Relation | 선·화살 테두리·글을 선택 fg로 바꾸고 각 점에 반지름 10의 원, 전체 선 길이 중앙에 **12×12** 드래그 사각형; 둘 다 선택 fg 및 `#0000ff/20` fill. Relation 전체 사각형/점 hit 범위 색칠은 dev 모드만(기본 꺼짐). |
| 호버 및 크기 변경 | 일반 요소 내부 손 모양, edge `0≤x≤5`/`W−5≤x≤W`, y도 동일한 **화면 좌표** 띠(줌과 무관)에서 방향별 resize, 모서리는 대각 조합. `noresize`/`autoresize` 모드에서는 이 방향을 반환하지 않는다. 수동 resize 최소 변 `2g`. Relation의 우선순위: 중앙 사각형 MOVE → 점의 **포함 사각형**(보이는 원과 다름) HAND → 선분 거리 `<5` CROSS → DEFAULT. 일반 호버는 추가 선·채우기 없이 커서만 바뀐다. |
| Sticking | `show_stickingpolygon=true`가 기본. 선택 요소 메타 레이어에만 `#64b4ff`, 1 px dashed `8/5`, 투명 fill로 접착 경계를 덧그린다. 기본 경계는 100% 논리 외곽 사각형(Note의 접힘 제외), 템플릿 Class는 별도 경로, Relation은 없음. 끝이 붙는 순간을 위한 별도 스냅 점/색은 신형 경로에 없고, 붙음 판정은 100% 좌표에서 사용한다. |
| 고무줄(라쏘) | 검정 1 px `8/5` 점선 stroke, fill 없음, `(0,0,W−1,H−1)`; 시작점과 커서로 정한 드래그 사각형은 좌상단/우하단을 반대 방향 드래그에 맞춰 뒤집음. 캔버스 `META_KEY`(Windows Ctrl) 조건에서 열리고, 드래그 중 점은 격자 스냅하지 않는다. |

[ComponentSwing.java:29–38][component] · [DrawHandler.java:73–81][draw-queue1] · [NewGridElement.java:155–175, 224–274, 496–498, 531–569][new-selection] · [ThemeLight.java:23–31][light] · [ThemeDark.java:23–31][dark] · [Relation.java:47–67, 123–132, 173–184][relation] · [RelationPointHandler.java:33–46, 84–91, 163–177][point-paint] · [RelationPointList.java:183–188][point-list] · [RelationPointConstants.java:5–7][point-constants] · [SharedConfig.java:10–12](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/control/config/SharedConfig.java#L10-L12>) · [SimpleStickingPolygonGenerator.java:12–16](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/sticking/polygon/SimpleStickingPolygonGenerator.java#L12-L16>) · [GridElementListener.java:104–117](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/GridElementListener.java#L104-L117>) · [SelectorFrame.java:51–96](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/SelectorFrame.java#L51-L96>) · [DiagramListener.java:31–60](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/DiagramListener.java#L31-L60>) · [UniversalListener.java:88–112][drag]

## 5. 줌, 스냅, 정수 연산

- `g`는 **1..20의 정수**, **10%..200%**(10% 단위), 기본 `g=10`. `getZoomFactor()`는 Java **float** `g/10.0f`, 이후 좌표 계산에서 double로 올라간다. 확대 변경 시 컴포넌트 X/Y/W/H를 정수 `v*g_new/g_old`로 변환(곱 먼저, 나눗셈 trunc) 후 `g_new` 배수로 **내림**한다. 새 Relation 내부 점은 100% 논리 좌표이므로 `zoomEntities`는 따로 직접 확대하지 않는다(`instanceof` 점 확대 코드는 레거시 Relation에만 해당); 현행 bounds 정규화는 §3.4. 화면 origin 자체의 확대는 별도의 정수 나눗셈. 수동 줌 피벗은 viewport에 스크롤 위치를 더한 마우스 점 `p`, 이동량 `p−p*g_new/g_old`를 `g_new` 격자 내림하여 요소를 이동하고 원점에는 역방향 이동량의 내림을 적용한다. [Constants.java:64–82][constants] · [DiagramHandler.java:309–435][zoom] · [DrawPanel.java:528–570](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DrawPanel.java#L528-L570>)
- `getRealSize()`/`getRealRectangle()`은 현재 `v*10/g`를 정수화. 실제 path와 글 앵커는 다시 `·z`, 도형에는 화면 반픽셀 보정 적용. 글 크기 `f*g/10`은 AttributedString에서 소수 유지(`Font` 구성 정수 크기는 기본 FontMetrics/가족 해석용); 텍스트 배치 단계는 확대 전의 `T,w`, 실제 정렬 시에는 확대 후 텍스트 폭을 사용한다. **stroke 폭과 dash 간격은 화면 다이어그램 줌에서 확대되지 않는다.** 도형 길이(화살촉 13·원 반지름·구분선 길이 등), border insets, baseline 간격은 확대된다. 내보내기 자체의 변환은 이 줌과 별개라 stroke까지 확대한다. [NewGridElement.java:323–337](<../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/NewGridElement.java#L323-L337>) · [FontHandler.java:68–94, 148–170][font] · [DrawHandlerSwing.java:70–90, 114–212][swing-shapes] · [OutputHandler.java:212–224][export-image]
- `realignTo`는 Java `%` 후 방향 보정, 내림은 음수에서 0 방향 절삭이 아니라 `−14→−20`(g=10); 올림 `−14→−10`. 사용자 드래그의 셀 좌표는 `g*trunc((p−trunc(g/2))/g)`의 새·이전 차이다. 선에서 새 꺾임점을 추가할 때는 100%에서 가까운 10으로 정렬하며 정확한 절반은 0에서 멀어지는 쪽(`±5→±10`). **그리기 자체는 격자에 다시 얹지 않는다**(소수 점, 15 px 거리 라벨, 프레임 및 대각선을 보존). [SharedUtils.java:44–88][snap] · [UniversalListener.java:100–111][drag] · [RelationPointHandler.java:63–75, 149–160][point-paint] · [RelationPointList.java:95–105][point-list]

## 6. PNG/JPG 출력

1. easy-uml은 전체 내보내기이므로 먼저 선택 해제(선택 오버레이 미출력), UMLet의 내보내기로 넘긴 뒤 선택과 이전 줌 복구. UMLet 자체는 선택이 남아 있으면 선택 부분만 출력하는 경로를 가짐. `setGridAndZoom(10,false)`에서 작업하므로 수동 줌 피벗은 적용하지 않는다. 빈 그림은 easy-uml이 거부한다. [ImageExport.java:70–102](<../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/app/ImageExport.java#L70-L102>) · [OutputHandler.java:67–82](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/io/OutputHandler.java#L67-L82>)
2. **컴포넌트 bounds** 합집합을 기준(보이는 잉크의 경계 아님, Relation의 보이지 않는 여백 포함), `P=printPadding` 기본 **20 px**를 사방 추가: `xmin=min(x−P)`, `ymin=min(y−P)`, `xmax=max(0,max(x+W+P))`, `ymax=max(0,max(y+H+P))`. PNG/JPG는 `TYPE_INT_RGB`; 최종 폭·높이 `(xmax−xmin)·s,(ymax−ymin)·s`(`exportScale=s`, 기본 **1**, 각 0 축이면 그 축은 1). `(-xmin·s,-ymin·s)` 평행이동 → clip → 불투명 흰 배경 → `scale(s,s)` 벡터 렌더링. 화면을 다운받아 확대하거나 흰색을 투명 PNG로 바꾸지 않는다. 선택·라쏘·격자 없이 요소만 복제해 원래 layer로 그리며 라이트 테마 강제, 문서 font handler 유지. [Config.java:41–61][config] · [DrawPanel.java:169–186](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DrawPanel.java#L169-L186>) · [OutputHandler.java:212–255][export-image] · [DiagramHandler.java:57–62](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DiagramHandler.java#L57-L62>)
3. `EXPORT_DISPLACEMENT=0.5` 및 내보내기용 별도 이동 루틴은 있지만 **신형 요소의** `ComponentSwing.translateForExport()`에선 사용이 주석 처리되어 있다. 따라서 PNG/JPG도 §1의 일반 `+0.5`만 적용. `exportDpi` 기본 null; 값이 있으면 writer 메타데이터에서 시도(픽셀 크기를 바꾸지 않음). JPEG은 기본 ImageIO 인코더/파라미터에 위임하므로 모양 검증의 기준은 PNG로 잡는다. [Constants.java:79–82][constants] · [ComponentSwing.java:40–44][component] · [OutputHandler.java:154–209](<../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/io/OutputHandler.java#L154-L209>)

## 7. `확인 필요` — 픽셀 비교 기준 샷

| 확인할 항목 | 원본 캡처 또는 산출물 |
|---|---|
| `확인 필요` 물리 글꼴과 글리프 fallback, 실측 `T`,`Hₘ`, underline 위치/굵기, baseline 픽셀 | Windows, 실제 출시 JRE·OS 배율 100%, 100% 줌에서 `Hy`, `Agjpqy 0123`, `한글`, `«actor»`, bold/oblique/underline 및 12·14·32 글자를 포함한 Class/Generic을 미선택 화면과 PNG로 모두 캡처한다. 물리 폰트 이름 식별은 픽셀 판독만으로 단정하지 말고 기준 JRE의 매핑/폰트 목록과 대조한다. |
| `확인 필요` Java2D 경계/AA 및 두 번 정규화의 픽셀 결과, 작은 화살촉의 클리핑 | 격자 끈 100%에서 가로/세로/±45° 선, 2·4점 구간, 두 끝 모두 화살촉, 매우 짧거나 0길이 구간, 긴 양쪽 다중성과 여러 줄 라벨을 한 장에 배치해 무손실 캡처. 사각형 우측·아래 마지막 픽셀과 dash 코너를 확대 비교한다. |
| `확인 필요` 같은 layer 겹침의 실제 픽셀(메시지·활성 막대·Note), 선택 overlay·접착 경계 설정 | 넓은 시퀀스 다이어그램, 중첩 활성 막대와 흰 note/회색 lifeline을 겹쳐서 미선택/선택/라쏘 드래그 중 화면을 각각 캡처. `show_stickingpolygon`을 켠 샷과 끈 샷으로 상자 모서리·선택 원 및 중앙 사각형을 대조한다. |
| `확인 필요` 확대와 출력의 장치 변환 차이(기준 머신 포함) | 동일 입력을 70/100/150% 화면과 출력 배율 1/2 PNG로 재현, PNG 바깥 20/40 px와 구성요소 bounds 여백·`lw=1` 테두리·dash·`bg=#e0e0e0` 혼합색을 픽셀로 확인한다. 다크 UI에서도 내보낸 1× PNG가 라이트와 같은지 별도 확인한다. |

## Rust 구현 메모

| 항목 | 일반 2D API 매핑 |
|---|---|
| 화면 / 색 | 화면 전체 rect(`clear`), 옵션 격자 `line`; 테마별 색과 RGBA를 분리하고 source-over. 기본 bg alpha 0과 명시 bg alpha 125를 구별. |
| 공통 좌표 / 스타일 | 요소별 clip rect 안에서 도형의 `p·z+0.5`, 오른쪽/아래 클램프를 적용. fill 먼저, stroke 다음. 캔버스 줌에서 stroke/dash를 스케일하지 않고, 요소 내부 pass 순서와 요소 layer를 따로 보존. |
| 글꼴 및 계측 | shaping된 `text`의 baseline과 visible advance/ink bounds로 합성; 생성기에는 full advance/ascent+descent를 별도 제공. 줄 전체 스타일과 실제 폰트 fallback을 유지. |
| Class | rect + `line` 구분선 + baseline `text`: 헤더 중앙, 필드/메서드 왼쪽. 머리/칸 크기는 먼저 10 격자 올림. |
| Generic | rect 3종; 헤더의 일반 텍스트는 가운데 앵커, 몸통·활성화에는 텍스트 없음. 헤더 너비 20 격자, 몸통·활성화 폭 20. |
| Frame | 외곽 `rect`, 열린 3구간 `path`(위/왼쪽은 외곽과 공유), 제목 left-baseline `text`. 분기선은 별도 Relation. |
| Note | 폐쇄 `path` 하나 fill/stroke, 접힘 열린 `path` 하나 stroke, left-baseline `text`. |
| Relation 몸통/화살 | 구간별 `line`/dash 독립 호출, 끝 기호는 open/closed `path` 또는 ellipse/arc. 원래 점 배열은 렌더 단축 전 좌표로 보존. |
| Relation 글/bounds | 단일행 baseline `text`와 논리 좌표의 관계 텍스트 bounds를 함께 산출. 라벨 기준은 경로 총길이 중앙, `m1`/`m2`는 양끝의 15 px 위치. 모델-뷰 rect 재정렬과 점 역이동을 한 단계로 적용. |
| 선택·호버 | stroke/text override 뒤 메타 rect/circle, 접착 경계 dashed path. hit 영역을 드로잉 경계와 분리. 라쏘는 화면 좌표 dashed rect. |
| 줌·스냅 | 컴포넌트 정수 bounds와 로컬 소수 기하를 분리. 좌표 변환, 격자 스냅, 반픽셀 렌더 오프셋을 각각 한 번씩 적용. |
| PNG/JPG | 오프스크린 RGB surface, content bounds + 20 pad, scale·translate 후 같은 벡터 draw list(선택/격자 제외), PNG/JPEG 핸드오프. |

<!-- 아래는 본문 file:line 인용의 링크 정의다. -->
[draw-style]: <../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/diagram/draw/DrawHandler.java#L226-L242>
[draw-color]: <../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/diagram/draw/DrawHandler.java#L137-L185>
[draw-queue1]: <../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/diagram/draw/DrawHandler.java#L45-L81>
[draw-queue2]: <../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/diagram/draw/DrawHandler.java#L252-L267>
[draw-metrics]: <../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/diagram/draw/DrawHandler.java#L88-L135>
[draw-print]: <../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/diagram/draw/DrawHandler.java#L310-L334>
[swing-border]: <../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/draw/swing/DrawHandlerSwing.java#L43-L58>
[swing-shapes]: <../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/draw/swing/DrawHandlerSwing.java#L70-L212>
[swing-paint]: <../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/draw/swing/DrawHandlerSwing.java#L157-L212>
[swing-measure]: <../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/draw/swing/DrawHandlerSwing.java#L74-L90>
[stroke]: <../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/control/util/Utils.java#L90-L115>
[aa]: <../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/control/util/Utils.java#L118-L133>
[font]: <../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/FontHandler.java#L15-L94>
[font-metrics]: <../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/FontHandler.java#L96-L170>
[formatted]: <../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/FormattedFont.java#L31-L91>
[panel-paint]: <../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DrawPanel.java#L502-L517>
[grid-paint]: <../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DrawPanel.java#L460-L481>
[constants]: <../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/control/constants/Constants.java#L64-L96>
[config]: <../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/control/config/Config.java#L41-L75>
[layer]: <../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/facet/common/LayerFacet.java#L13-L27>
[light]: <../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/diagram/draw/helper/theme/ThemeLight.java#L9-L64>
[dark]: <../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/diagram/draw/helper/theme/ThemeDark.java#L9-L64>
[theme]: <../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/diagram/draw/helper/theme/Theme.java#L11-L73>
[export-image]: <../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/io/OutputHandler.java#L212-L255>
[facet-settings]: <../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/facet/Settings.java#L41-L136>
[new-text]: <../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/NewGridElement.java#L90-L113>
[text-facet]: <../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/facet/common/TextPrintFacet.java#L30-L170>
[class-panel]: <../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/classdiagram/PanelText.java#L21-L118>
[class-convert]: <../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/classdiagram/ClassDiagramConverter.java#L94-L342>
[seq-panel]: <../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/sequence/PanelText.java#L21-L127>
[seq-convert]: <../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/sequence/SequenceDiagramConverter.java#L24-L155>
[seq-layout]: <../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/sequence/SequenceLayouter.java#L17-L185>
[header]: <../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/sequence/ParticipantTextBuilder.java#L14-L59>
[statement]: <../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/sequence/StatementLayout.java#L19-L235>
[route]: <../../_ref/easy-uml/umlet-standalone/src/main/java/com/easyuml/classdiagram/RelationRouter.java#L16-L181>
[lt-tokens]: <../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/facet/RelationLineTypeFacet.java#L49-L179>
[relation]: <../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/Relation.java#L47-L185>
[arrows]: <../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/helper/RelationDrawer.java#L21-L201>
[arrow-end]: <../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/facet/ArrowEnd.java#L32-L244>
[point-list]: <../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/helper/RelationPointList.java#L88-L250>
[point-paint]: <../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/helper/RelationPointHandler.java#L33-L208>
[point-constants]: <../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/helper/RelationPointConstants.java#L5-L7>
[line-dir]: <../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/control/basics/geom/Line.java#L43-L96>
[line-text]: <../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/facet/LineDescriptionFacet.java#L30-L156>
[line-text-coord]: <../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/relation/facet/LineDescriptionUtils.java#L15-L129>
[snap]: <../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/control/SharedUtils.java#L24-L88>
[component]: <../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/element/ComponentSwing.java#L29-L44>
[new-selection]: <../../_ref/easy-uml/umlet-elements/src/main/java/com/baselet/element/NewGridElement.java#L155-L569>
[drag]: <../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/gui/listener/UniversalListener.java#L88-L112>
[zoom]: <../../_ref/easy-uml/umlet-swing/src/main/java/com/baselet/diagram/DiagramHandler.java#L309-L435>

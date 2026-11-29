# 04. 해석·변환·되쓰기 파이프라인

- 상태: 초안 (검토 대기)
- 원칙: **원본 약속 문서와 영역 설계 문서를 그대로 기준으로 삼는다.** 이 문서는 그것을 Rust로 옮길 때의 대응과 결정만 적는다. 원본과 이 문서가 다르면 원본 문서가 기준이다.

| 원본 기준 문서 (`_ref/easy-uml/`) | 다루는 것 |
| --- | --- |
| `docs/contracts/model-json.md` + `examples/` 11쌍 | 파서 출력 schema 1 |
| `docs/contracts/id-rule.md` | 클래스·참여자·관계 ID |
| `docs/contracts/layout-comment.md` | `@layout @size @font @route @style`, 클래스 `style` 되쓰기 |
| `docs/contracts/parser-invocation.md` | 300ms 대기, 최신 결과만 반영, 오류 표시 |
| `docs/class/design.md` | 클래스 패널 글, 크기, 배치, 연결선 |
| `docs/sequence/design.md` | 시퀀스 패널 글, 크기, 배치, 메시지, §11 기준 좌표표 |
| `docs/sync/*.md` | 주석 읽기·쓰기 사용법 |

## 1. 흐름 (원본과 같음)

```
코드 글 ──(300ms 조용)──▶ parse ──▶ Model(schema 1)
                                     │
                     sync.read ◀─────┤  comments → fixed, sizes, fonts, routes, styles
                                     ▼
              convert(model, fixed, sizes, fonts, routes, styles, previous, measurer)
                                     ▼
                       Vec<ElementSpec>  (UMLet 요소 명세)
                                     ▼
                apply: 캔버스 요소를 key로 맞춰 갱신 (앱 상태 한 곳)
                                     ▼
                          render (02-rendering.md)

캔버스 편집(놓기·크기·색·글자·선) ──▶ sync.write ──▶ 코드 글 편집 ──▶ 위 흐름
```

## 2. 핵심 결정: 중간 표현은 UMLet 요소 명세 그대로

원본 변환기의 결과는 `ElementSpec{key, id, bounds, panelAttributes, additionalAttributes}`다(class design §2). Rust도 **같은 구조와 같은 값**을 만든다.

```rust
struct ElementSpec {
    key: String,                 // "class:Animal", "relation:0", "participant:A", "message:4" ...
    kind: ElementKind,           // UmlClass | UmlGeneric | UmlFrame | UmlNote | Relation
    bounds: Rect,                // 확대 100% 기준 절대 px, i32
    panel: String,               // UMLet 패널 글 (예: "*Animal*\n--\n+String name")
    points: Vec<(f64, f64)>,     // Relation만. bounds 왼쪽 위 기준 상대 좌표 (additional_attributes)
}
```

이렇게 정하는 이유:

1. **원본 Java 테스트를 거의 그대로 옮길 수 있다.** 원본 변환기 테스트는 패널 글 문자열과 좌표를 비교한다(sequence design §11 좌표표 등). 같은 표현을 쓰면 기대 값을 그대로 가져온다.
2. **그림이 원본과 같아진다.** 렌더러는 UMLet이 이 패널 글을 해석해 그리는 규칙(`02-rendering.md`)을 그대로 구현한다. 굵게(`*…*`), 구분선(`--`), `bg=`, `fg=`, `fontsize=`, `lt=`, `m1=`, `m2=`, `layer=`, `group=`가 같은 뜻을 갖는다.
3. **원본 기준 자료(`ref/*.uxf`)와 바로 비교할 수 있다.** `.uxf`는 이 네 칸을 XML에 담은 것이다. (앱 기능으로서의 `.uxf` 열기·저장은 뺐다. 00 §4)

**단, 패널은 문자열이 아니라 타입으로 들고 다닌다**(`05-architecture.md` 11절의 `Panel`). 위 `panel: String`은 원본과 비교할 때의 모양이고, 실제 구조체는 `panel: Panel`이다. `Panel::to_umlet()`이 원본과 같은 패널 글을 만들어 내므로 원본 테스트의 기대 문자열과 `ref/*.uxf`를 그대로 비교할 수 있다. 사용자 글은 `Line::Text`로만 들어가므로 #105 B7(사용자 글이 설정으로 읽힘)은 생길 수 없다. 원본의 이스케이프 규칙(class §4, sequence §5)은 `to_umlet()`과 `.uxf` 쓰기에서만 쓴다.

렌더러가 해석하는 패널 글 문법은 **변환기가 만드는 부분집합 + `.uxf`에서 오는 핵심 5종의 일반 문법**으로 제한한다. 나머지 UMLet facet은 `.uxf`에서 읽어도 원문 보존만 한다.

## 3. 영역별 대응

### parse

- 입력: 코드 글. 출력: `model-json.md` schema 1과 같은 구조체(serde). 위치는 줄 1부터, 칸 0부터, offset UTF-16, 끝 미포함.
- 구현 방식(0단계 시험 결과를 근거로 제안): `merman-core =0.11.0`(MIT/Apache, Mermaid.js 문법·DB의 Rust 이식)으로 문법 검사와 의미를 얻고, 원문 위치는 별도 스캐너로 계산한다. 원본이 Mermaid 공식 DB를 쓰고 jison에 위치 기록만 더한 방식(발표 15쪽)과 같은 구조다.
  - 시험 결과: 예시 11쌍 정확히 일치(오류 08·09 문구 포함), 공식 예제 76개 수용.
  - 남은 확인: 공식 예제 76개의 **전체 출력**을 원본 Node 브리지 출력과 비교(수용만 확인했음). merman은 Mermaid 12.3을 따르고 원본은 12.0.0이므로 차이 목록을 만든다.
  - 이 확인이 실패하면: merman의 lexer를 참고해 class·sequence 부분집합 파서를 직접 만든다(원본 grammar 기준).
- 전처리 규칙(front matter 지우기, 엔티티 보존, PUA 표시, `%%` 주석 추출)은 원본 `mermaid-bridge/src/{prep,comments,range}.mjs`와 그 테스트를 기준으로 옮긴다.
- 오류 한국어 안내는 원본 `ErrorText.java`와 그 테스트 문구를 그대로 쓴다.

### convert (class)

- `docs/class/design.md` §4~§10을 그대로 구현: `ClassTextBuilder` → `BoxSizer` → `ClassLayouter` → `RelationRouter`.
- 입력에 손으로 정한 크기·글자 크기·경로를 받는 확장(`convert(model, fixed, sizes, fonts, routes, previous, measurer)`)은 원본 현재 코드 기준. 문서와 코드가 다르면 **현재 코드와 테스트**가 기준(설계 문서 일부가 구현보다 오래됨).
- 크기 상한 10000px, 정수 넘침 방지(#105 B8)도 원본 현재 코드 기준.

### convert (sequence)

- `docs/sequence/design.md` §4~§9를 그대로 구현. §11 좌표표가 첫 골든 테스트.
- `@style` 색 입력(7인자 형태)과 `group=seq-<name>`, 레이어 −1/1 규칙 포함.
- 중앙 연결 메시지(#137): 원본은 NPE로 이전 그림을 유지한다. 새 앱은 `to`가 없는 메시지를 `skipped`로 돌리고 나머지를 그린다. 결함 수정이므로 일치 대상에서 제외한다.

### 글 너비 측정 (TextMeasurer)

- 원본은 `FontTextMeasurer`(SansSerif 14pt, `fontsize=`에 비례)로 잰다. 상자 크기가 10px 단위로 올림되지만 경계에서 원본과 너비가 달라질 수 있다.
- 새 앱은 **원본 JVM이 SansSerif에 연결하는 실제 글꼴**(Windows: 확인 필요, 보통 Arial + 한글 대체 글꼴)을 OS에서 찾아 같은 크기로 잰다. 어떤 글꼴인지는 `02-rendering.md`와 기준 캡처로 확정한다.
- 테스트는 원본과 같은 가짜 측정기(글자당 10px, 줄 높이 20px 등 원본 테스트의 값)를 쓴다.

### sync

원본 `com.easyuml.sync`의 함수를 하나씩 옮긴다. 모두 "글 → 글" 또는 "글 → 값" 순수 함수다.

| 원본 클래스 | 하는 일 | 원본 테스트 |
| --- | --- | --- |
| `LayoutComments` | `@layout` 읽기·쓰기 | `LayoutCommentsTest` |
| `CanvasMoves` | 요소 key → 이름, 화면 → 100% 좌표, 여러 상자 기록 | `CanvasMovesTest` |
| `BoxComments`, `BoxLook` | `@size`, `@font` | `BoxCommentsTest` |
| `ClassStyles`, `ClassColors` | 클래스 `style` 문장 되쓰기 | `ClassStylesTest`, `ClassStylesBridgeTest` |
| `SequenceStyles` | `@style` | `SequenceStylesTest`, `SequenceStylesBridgeTest` |
| `CanvasStyles` | 바뀐 꾸밈 고르기·한꺼번에 쓰기·못 쓴 것 돌려주기 | `CanvasStylesTest` |
| `RelationIds`, `RouteComments` | 관계 ID, `@route` | `RouteCommentsTest` |
| `DiagramDeclaration`, `CommentSpace` | 선언 줄 찾기, 주석 공백 규칙 | `DiagramDeclarationTest`, `CommentSpaceTest`, `InlineDeclarationBridgeTest`, `UnicodeIndentBridgeTest` |

- 문자열 위치는 원본과 같이 UTF-16 기준으로 계산하고, Rust 문자열 편집 직전에 바이트 위치로 바꾼다. 변환은 한 함수에만 둔다.
- 결과는 "코드 글 편집 목록"(`Vec<TextEdit{range, text}>`)으로 돌려준다. 코드창은 이 편집을 한 번의 undo 단위로 적용하고 커서를 원본 규칙대로 유지한다.

### apply (원본 `DiagramApplier`)

원본 동작을 유지한다.

- 이전에 만든 요소만 key로 맞춰 바꾸고, 수동 요소(`.uxf`에서 온 것 등)는 보존한다.
- 다음 변환의 `previous`에 지금 화면 위치를 넘긴다(class: 상자 위치·너비, sequence: 머리 상자 위치, 원점·확대 보정).
- `fixed`는 주석 위치. 새로 적거나 고친 주석은 코드 좌표가 우선이고, 그대로인 주석은 이후 화면 이동을 보존한다.
- 화면 끌기·확대로 모든 생성 요소가 같은 만큼 움직인 경우는 편집이 아니다(`absorbWholeMove`).
- 같은 관계 ID의 선은 다시 그릴 때 `fontsize=`·`fg=`를 이어받는다(#63·#65).
- 저장 때 위치·꾸밈·경로 고정(`pinBoxPositions`, `stylesToPin`, `routesToPin`), 다시 그리지 않음.
- 코드가 공백뿐이면 생성 요소만 지운다.

원본 결함은 고친다(일치 대상 아님):

| 원본 결함 | 새 앱 |
| --- | --- |
| #112 C2: 코드에 적을 수 없는 캔버스 편집이 다른 편집의 다시 그리기에서 경고 없이 사라짐 | 다시 그릴 때 그런 편집이 있는 요소는 오버레이로 남기거나, 사라지기 전에 상태 줄로 알린다. 방식은 05에서 결정 |
| #122: 전역 맵에 버린 요소가 남음 | 요소는 문서가 소유. 전역 맵 없음 |
| #132: 격자 밖 좌표가 격자로 보임 | 모델 좌표 그대로 그림. 단, 원본의 "끌 때 격자 맞춤"은 유지 |
| 다시 그릴 때 캔버스 undo 기록을 비움(#51 절충) | 05의 undo 설계에서 결정. 기본은 원본과 같게 시작 |

## 4. 호출 시점 (원본 `parser-invocation.md`와 같음)

- 마지막 입력 뒤 300ms 조용하면 해석. 작업 스레드 하나. 가장 최신 글의 결과만 화면에 반영.
- 해석 오류면 상태 줄에 안내, 마지막 성공 그림 유지.
- 해석은 같은 프로세스 안 함수 호출이라 원본의 시작 15초·요청 3초 제한과 재시작 처리는 필요 없다. 대신 해석이 오래 걸리는 입력(아주 큰 글)에 대비해 작업 스레드에서 돌리고 화면은 막지 않는다.

## 5. 저장 형식

- `.mmd`: 원본 `MermaidFiles` 규칙 그대로. UTF-8 BOM 없음, LF, 읽을 때 BOM 제거·CRLF/CR 정규화, 5 MiB 상한(읽기·쓰기 모두), 같은 폴더 임시 파일에 쓴 뒤 교체.
- `.uxf`: 원본 `DiagramFileHandler` 형식. zoom_level과 요소 좌표의 관계는 원본 코드 기준으로 `02-rendering.md`에서 확정(인벤토리에서 "현재 줌 좌표로 저장" 주의가 나옴).

## 6. 결정 대기

| 항목 | 상태 |
| --- | --- |
| #105 B7 사용자 글 보호 | 해결: 타입 있는 패널(2절) |
| #111 한글 클래스 색 | 해결: `%% @style <이름> fill:…`로 적음 (00 §5) |
| 원본 한계 해소용 새 주석 형식(`@style` 윗줄 부착, 관계 `@font`·`@style`) | 형식 초안을 `docs/design/contracts-ext.md`로 따로 쓴다. 원본 약속 문서와 충돌하지 않는 추가만 허용 |
| 측정 글꼴 | P0에서 원본 JRE로 확정 |

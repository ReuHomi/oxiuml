# 06. 검증 방법

- 상태: 초안 (검토 대기)
- 목표: "원본과 같다"를 사람의 눈이 아니라 테스트로 확인한다. 사람 검수는 테스트로 잡을 수 없는 것(IME, 실제 손 조작 느낌, OS 화면 틀)만 맡는다.

## 1. 기준 자료 (`docs/design/ref/`, 원본 main `5a3f233`으로 생성)

| 자료 | 개수 | 만든 방법 |
| --- | --- | --- |
| `*.png` | 12 | 원본 파이프라인(NodeMermaidParser → 변환기 → DiagramApplier → ImageExport)을 화면 없이 실행 |
| `*.uxf` | 12 | 같은 실행에서 UMLet 저장. **원본 변환기가 만든 요소 명세 그대로**(종류, 좌표, 패널 글, 점 목록) |
| `parse/*.mmd`, `parse/*.json` | 76쌍 | 원본 Node 브리지로 공식 예제를 해석한 결과 |
| 화면 캡처 | 0 | 자동 캡처 실패. 수동 캡처 목록은 5절 |

재생성 방법은 `ref/README.md`. 기준이 바뀌면(원본 main이 바뀌면) 다시 만들고 차이를 검토한다.

## 2. 층별 검증

| 층 | 입력 → 비교 대상 | 통과 기준 |
| --- | --- | --- |
| 해석 | 예시 11쌍, 공식 76개 → `examples/*.json`, `ref/parse/*.json` | JSON 깊은 비교 완전 일치. 차이는 허용 목록에 이유와 함께 적어야 통과 |
| 측정 | 원본 JRE에서 뽑은 글자 너비 표(문자열 200개 × 글자 크기 10~32) → Rust 측정값 | 차이 0.01px 이하. 상자 크기 계산 결과(10px 올림 후)는 완전 일치 |
| 변환 | 12개 입력 → `ref/*.uxf`의 요소 목록 | 요소 종류·좌표·크기·패널 글·점 목록 완전 일치 |
| 변환 (단위) | 원본 Java 변환기 테스트의 기대 값 | 그대로 옮긴 테스트 통과 (sequence §11 좌표표 포함) |
| 그리기 | `ref/*.uxf`를 Rust 렌더러로 PNG 출력 → `ref/*.png` | 이미지 크기 완전 일치. 픽셀 비교는 글자 영역을 가린 뒤 선·도형 픽셀 일치율 99.5% 이상, 글자 영역은 잉크 경계 상자가 ±1px |
| 되쓰기 | 원본 sync 테스트 13개 + 파이프라인 4개의 입력·기대 글 | 기대 글과 바이트 단위 일치 |
| 조작 | 원본 `UmletStickingTest`, UMLet `StickablesTest`, `RelationRoutesToCodeTest`, `CanvasStylesToCodeTest`의 조작 순서를 oxiuml-core `interact`에 이벤트로 재생 | 결과 좌표·점 목록·코드 글 일치 |
| 앱 | 원본 app 테스트 15개(01 §표: 저장·다시 열기, 닫기 경고, 내보내기, 분할선 등) | 같은 시나리오를 oxiuml-core + app 테스트로 재현해 통과 |

**변환 층의 의미:** 렌더러는 `.uxf`로, 변환기는 `.uxf` 비교로 각각 따로 검증된다. 둘 다 통과하면 코드 → 그림 전체가 원본과 같다.

## 3. 원본 Java 테스트 이식표

원본 테스트 소스 위치: `_ref/easy-uml/umlet-standalone/src/test/java/com/easyuml/`.

| 원본 묶음 | Rust 위치 | 비고 |
| --- | --- | --- |
| `parser/*Test`, `mermaid-bridge/test/*.test.mjs` | `oxiuml-core/tests/parse_*.rs` | Node 테스트의 위치·유니코드·PUA 경우 포함 |
| `classdiagram/*Test` | `oxiuml-core/tests/convert_class_*.rs` | 원본과 같은 가짜 측정기 |
| `sequence/*Test` | `oxiuml-core/tests/convert_sequence_*.rs` | 같음 |
| `sync/*Test` | `oxiuml-core/tests/sync_*.rs` | 표 형태 테스트 |
| `parser/integration/*Test` | `oxiuml-core/tests/pipeline_*.rs` | 실제 해석 → 변환 → 주석 → 다시 열기 |
| `app/*Test` | `oxiuml-core/tests/app_*.rs` + `app/tests` | Swing에 묶인 부분은 시나리오만 옮김 |

이식할 때 원본 테스트 이름을 Rust 테스트 이름 주석에 남겨 대응을 추적한다.

## 4. 성능 기준

| 항목 | 원본 | 새 앱 목표 |
| --- | --- | --- |
| 배포 크기 | 143 MB ZIP (실측) | 단일 실행 파일 15 MB 이하 |
| 시작 → 첫 화면 | 미측정 (JVM + Node) | 500 ms 이하 |
| 클래스 50개 해석 → 그림 | 3초 안 (원본 테스트 기준) | 100 ms 이하 |
| 끌기 중 화면 | | 60 fps, 요소 500개 |

## 5. 사람 검수 (구현 마지막 단계)

- 원본 발표의 시연 1·2 순서를 그대로 새 앱에서 진행(Windows·macOS).
- 한글 IME: 조합 중 글자, 후보창 위치, 조합 중 300ms 대기, 커서.
- 원본과 나란히 띄워 같은 `.mmd`를 열고 화면 캡처 비교: 첫 실행, 메뉴 각각 펼침, 선택 상태, 붙음 테두리, 라쏘, 150% 줌, 파일 대화창, 닫기 경고. 원본 캡처는 사용자 PC에서 원본 앱으로 찍는다(자동 캡처 실패).
- 01·02·03의 `확인 필요` 항목 13개는 이 캡처로 닫는다.

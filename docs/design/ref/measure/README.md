# P0 측정 기준 자료

- 만든 도구: `tools/refcapture/FontProbe.java` (원본 standalone 클래스와 같은 classpath로 실행)
- 환경: Windows 11, Java 23.0.2 (원본 Windows 묶음은 jlink JRE를 넣는다. 버전이 달라도 Windows 글꼴 연결은 같은 규칙이지만, 묶음 JRE로 한 번 더 돌려 확인할 것)

## 결과 1: 원본 그림 글꼴 (`fonts.txt`)

Java 논리 글꼴 `SansSerif`는 Windows에서 다음 순서로 글자를 찾는다.

| 스타일 | 1순위 | 2순위 (한글) | 그 뒤 |
| --- | --- | --- | --- |
| plain | Arial | Malgun Gothic | Wingdings, Symbol, Segoe UI Symbol, SimSun, MS Gothic … |
| bold | Arial Bold | Malgun Gothic Bold | 같음 |
| italic | Arial Italic | Malgun Gothic (기울임 없는 글꼴 → Java가 기울여 그림) | 같음 |

→ 새 앱의 Windows 그림 글꼴: `arial.ttf / arialbd.ttf / ariali.ttf` + `malgun.ttf / malgunbd.ttf`. 한글 기울임은 합성 기울임(oblique)으로 그린다.
→ macOS 연결은 **확인 필요**(맥에서 같은 도구 실행).

## 결과 2: 너비 표 (`measure.tsv`)

- `generator` 줄: 원본 변환기 측정기(`FontTextMeasurer`)의 결과. 상자 크기 계산에 쓰인다. 줄 높이 = 18.62109375 (14pt, ascent+descent).
- `layout` 줄: 그리기 쪽 측정(`TextLayout`). 크기 10~32, plain/bold/italic. advance, visible advance(끝 공백 제외), ascent, descent, 잉크 높이(`T`, 02 §1.2).
- 검산: `Animal` 14pt advance 42.79296875 = Arial 글꼴 단위 합 6260 / 2048 × 14. **hinting 없는 글꼴 단위 advance와 정확히 같다.** Rust 측정은 같은 글꼴 파일의 unscaled advance × 크기 / unitsPerEm으로 구하면 된다(kerning은 Java TextLayout 기본값이 끔 — 표와 비교해 확인).

P3(convert)의 측정 테스트는 이 표와 0.01px 안에서 같아야 한다(06 §2).

# oxiuml (easy-uml-rs-rewrite)

Mermaid 코드로 UML을 그리고, 손으로 다듬고, 한 파일에 함께 저장합니다.

[![CI](https://github.com/ReuHomi/oxiuml/actions/workflows/ci.yml/badge.svg)](https://github.com/ReuHomi/oxiuml/actions/workflows/ci.yml)

[English](README.md)

![왼쪽 Mermaid 코드, 오른쪽 다이어그램](docs/images/screenshot.png)

## 기능

- Mermaid 클래스·시퀀스 다이어그램을 코드로 쓰면 0.3초 뒤 그림이 그려집니다.
- 상자를 끌면 연결선이 붙어서 따라옵니다.
- 캔버스에서 바꾼 위치·크기·글자 크기·색·선 꺾임이 코드에 한 줄씩 남습니다.
- 캔버스에서 이름과 멤버를 바로 고칠 수 있습니다.
- PNG·JPG·SVG·PDF로 내보냅니다.
- 영어·한국어 화면(설정 > 언어).
- 실행 파일 하나. Java·Node.js·인터넷이 필요 없습니다.

## 설치

Releases에서 묶음을 내려받아 풀고 `oxiuml`을 실행합니다. 자세한 내용은 [docs/install.md](docs/install.md).

## 사용법

| 캔버스에서 | 코드에 생기는 줄 |
| --- | --- |
| 상자 끌기 | `%% @layout 이름 x y` |
| 상자 크기 바꾸기 | `%% @size 이름 너비 높이` |
| 글자 크기·색 바꾸기(우클릭) | `%% @font`, `style`, `%% @style` |
| 선 꺾기·끝점 옮기기 | `%% @route …` |

저장은 코드 파일(`.mmd`) 하나입니다. `%%` 줄은 다른 Mermaid 도구에서는 주석으로 무시됩니다.

## 명령줄

```sh
oxiuml check 그림.mmd              # 문법 오류 확인
oxiuml render 그림.mmd -o 그림.pdf  # PNG·JPG·SVG·PDF 내보내기
oxiuml --lang ko check 그림.mmd    # 한국어 안내
```

## 라이선스와 출처

GPL-3.0-or-later.

oxiuml은 팀 프로젝트였던 [easy-uml](https://github.com/ReuHomi/easy-uml)을 Rust로 다시 써서 가볍게 만들고 의존성(Java, Node.js, UMLet)을 크게 줄인 개인 작업입니다. 순수한 흥미와 Rust 탐구를 위한 토이 프로젝트이며, easy-uml 팀이나 학교와는 관련이 없습니다.

UMLet(그리기 방식), merman(Rust Mermaid 해석), Mermaid(다이어그램 언어)에 빚지고 있습니다.

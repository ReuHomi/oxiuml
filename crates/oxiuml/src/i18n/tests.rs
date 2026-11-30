//! Paired English/Korean ports of the application cases in Java's `ErrorTextTest`.

use oxiuml_syntax::{Diagnostic, DiagnosticKind, SourceText, TokenClass as T};

use super::{
    Lang, Msg, ParserDetail,
    messages::{Status, subject_particle},
};
use crate::diagnostics::message;

fn bilingual(msg: &Msg<'_>, ko: &str, en: &str) {
    assert_eq!(msg.text(Lang::Ko), ko);
    assert_eq!(msg.text(Lang::En), en);
}

fn syntax(expected: &[T], found: Option<T>) -> Diagnostic {
    Diagnostic {
        span: None,
        kind: DiagnosticKind::Syntax,
        expected: expected.to_vec(),
        found,
    }
}

#[test]
fn language_codes_are_exact_and_default_to_english() {
    assert_eq!(Lang::default(), Lang::En);
    assert_eq!("en".parse::<Lang>().unwrap(), Lang::En);
    assert_eq!("ko".parse::<Lang>().unwrap(), Lang::Ko);
    for code in ["", "KO", "en-US", "fr"] {
        assert!(code.parse::<Lang>().is_err(), "{code:?}");
    }
}

#[test]
fn class_error_uses_preceding_text_and_one_based_column() {
    let source = SourceText::new(include_str!(
        "../../../../_ref/easy-uml/docs/contracts/examples/08-error-class.mmd"
    ));
    let errors = oxiuml_syntax::parse(source.as_str()).diagram.unwrap_err();
    let error = &errors[0];
    bilingual(
        &message(error, Some(&source), error.span.map(|span| span.start)),
        "5번째 줄 10칸: '<|' 다음에 '--' 또는 '..'이(가) 와야 합니다.",
        "Line 5, column 10: Expected '--' or '..' after '<|'.",
    );
}

#[test]
fn unsupported_diagram_explains_the_first_declaration() {
    let errors = oxiuml_syntax::parse("flowchart TD\n  A --> B\n")
        .diagram
        .unwrap_err();
    bilingual(
        &message(&errors[0], None, None),
        "첫 줄은 classDiagram 또는 sequenceDiagram이어야 합니다.",
        "The first line must be classDiagram or sequenceDiagram.",
    );
}

#[test]
fn unclosed_class_body_has_both_position_and_eof_prefixes() {
    let source = SourceText::new("classDiagram\n  class A {\n");
    let mut error = syntax(&[T::StructStop, T::Member], Some(T::Eof));
    error.span = source.span(23..24);
    bilingual(
        &message(&error, Some(&source), error.span.map(|span| span.start)),
        "2번째 줄 11칸: 코드가 중간에 끝났습니다. '{' 다음에 '}' 또는 멤버가 와야 합니다.",
        "Line 2, column 11: The code ends too early. Expected '}' or a member after '{'.",
    );
}

#[test]
fn missing_message_target_ignores_unmapped_hints() {
    let source = SourceText::new("sequenceDiagram\n  A->>\n");
    let mut error = syntax(&[T::Other, T::Minus, T::Other, T::Name], Some(T::Newline));
    error.span = source.span(19..22);
    bilingual(
        &message(&error, Some(&source), error.span.map(|span| span.start)),
        "2번째 줄 4칸: '->>' 다음에 이름이 와야 합니다.",
        "Line 2, column 4: Expected a name after '->>'.",
    );
}

#[test]
fn eof_is_never_used_as_the_fragment() {
    // None is implicit EOF; both legacy EOF and EOF_IN_STRUCT map to the same class.
    for found in [None, Some(T::Eof)] {
        bilingual(
            &message(&syntax(&[T::End], found), None, None),
            "코드가 중간에 끝났습니다. 여기에는 end이(가) 와야 합니다.",
            "The code ends too early. Expected end here.",
        );
        bilingual(
            &message(&syntax(&[T::Other], found), None, None),
            "코드가 중간에 끝났습니다. 이 부분을 이해하지 못했습니다.",
            "The code ends too early. Cannot read this part of the code.",
        );
    }
}

#[test]
fn korean_particle_uses_the_last_syllable() {
    assert_eq!(subject_particle("이름"), "이");
    assert_eq!(subject_particle("멤버"), "가");
    assert_eq!(subject_particle("'}'"), "이(가)");
    assert_eq!(subject_particle("end"), "이(가)");
}

#[test]
fn expected_terms_are_distinct_limited_and_ordered() {
    let source = SourceText::new("-");
    let mut error = syntax(
        &[
            T::Other,
            T::Name,
            T::Name,
            T::Newline,
            T::StructStop,
            T::Text,
        ],
        Some(T::Minus),
    );
    error.span = source.span(0..1);
    bilingual(
        &message(&error, None, error.span.map(|span| span.start)),
        "1번째 줄 1칸: 'MINUS' 다음에 이름 또는 줄바꿈 또는 '}'이(가) 와야 합니다.",
        "Line 1, column 1: Expected a name or a line break or '}' after 'MINUS'.",
    );
}

#[test]
fn zero_width_span_falls_back_to_found() {
    let source = SourceText::new("-");
    let mut error = syntax(&[T::Other], Some(T::Minus));
    error.span = source.span(0..0);
    bilingual(
        &message(&error, Some(&source), error.span.map(|span| span.start)),
        "1번째 줄 1칸: 'MINUS' 다음을 이해하지 못했습니다.",
        "Line 1, column 1: Cannot read the code after 'MINUS'.",
    );
}

#[test]
fn fallback_detail_is_kept_and_prefixed_by_line_only() {
    let detail = "파서 내부 오류: boom";
    bilingual(
        &Msg::ParserError {
            line: None,
            detail: ParserDetail::Original(detail),
        },
        detail,
        detail,
    );
    bilingual(
        &Msg::ParserError {
            line: Some(2),
            detail: ParserDetail::Original(detail),
        },
        "2번째 줄: 파서 내부 오류: boom",
        "Line 2: 파서 내부 오류: boom",
    );
}

#[test]
fn native_parser_status_omits_node_startup_and_restart_guidance() {
    // The UI specification excludes the Java bridge's Node-only messages.
    bilingual(
        &Msg::Status(Status::ParserStartFailure("bridge missing")),
        "파서를 시작하지 못했다: bridge missing",
        "Cannot start the parser: bridge missing",
    );
    bilingual(
        &Msg::Status(Status::ParserUnavailable),
        "파서를 사용할 수 없다",
        "The parser is not available.",
    );
}

#[test]
fn editor_status_uses_the_ui_text_table() {
    for (status, ko, en) in [
        (Status::Idle, " ", " "),
        (
            Status::CanvasUpdateFailure("boom"),
            "캔버스 반영 실패: boom",
            "Cannot update the canvas: boom",
        ),
        (
            Status::PositionUpdateFailure("boom"),
            "옮긴 위치를 코드에 적지 못했다: boom",
            "Cannot write the new position to the code: boom",
        ),
        (
            Status::StyleUpdateFailure("boom"),
            "바꾼 크기·색·글자 크기를 코드에 적지 못했다: boom",
            "Cannot write the new size, color, or font size to the code: boom",
        ),
        (
            Status::RouteUpdateFailure("boom"),
            "바꾼 선 경로를 코드에 적지 못했다: boom",
            "Cannot write the new route to the code: boom",
        ),
        (
            Status::UnsupportedStatements(3),
            "그리지 않은 문장 3개",
            "Statements not drawn: 3",
        ),
        (
            Status::CanvasOnlyEditsLost,
            "다이어그램을 다시 그려 캔버스에서만 바꾼 내용이 사라졌습니다.",
            "Redrawing the diagram discarded canvas-only edits.",
        ),
    ] {
        bilingual(&Msg::Status(status), ko, en);
    }
}

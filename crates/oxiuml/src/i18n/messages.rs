//! English and Korean text for parser guidance, status, and CLI failures.

use std::borrow::Cow;

use oxiuml_syntax::{Pos, TokenClass};

use super::Lang;

/// A user-visible application message and its arguments.
pub(crate) enum Msg<'a> {
    /// A parser syntax error, with an optional editor position prefix.
    Syntax {
        position: Option<Pos>,
        ended: bool,
        fragment: Option<&'a str>,
        expected: &'a [TokenClass],
    },
    /// The source does not start with a supported diagram declaration.
    UnsupportedDiagram,
    /// A non-syntax parser failure, with an optional editor line prefix.
    ParserError {
        line: Option<usize>,
        detail: ParserDetail<'a>,
    },
    /// The editor's status line when no diagnostic is active.
    #[allow(dead_code, reason = "Reserved for the GUI status line")]
    Status(Status<'a>),
    OutputExtension,
    ExportScale,
    CannotWriteStdin,
    /// GUI file arguments cannot be combined with a subcommand.
    FilesWithCommand,
    /// Failure to read the specified file or stdin (`-`).
    ReadInput {
        file: &'a str,
        reason: &'a str,
    },
    /// Failure to produce CLI output.
    WriteOutput(&'a str),
    #[cfg(feature = "gui")]
    Gui(super::Label),
    #[cfg(feature = "gui")]
    File {
        operation: super::gui::FileOperation,
        path: String,
        error: Option<String>,
    },
    #[cfg(feature = "gui")]
    GuiStart(&'a str),
}

/// Non-syntax parser details. Unlike syntax errors, these get a line-only prefix.
pub(crate) enum ParserDetail<'a> {
    /// The input has an unsupported line ending.
    InvalidLineEnding,
    /// The source leaves insufficient markers to protect entity spelling.
    EntityMarkersExhausted,
    /// The input violates a semantic rule of its diagram type.
    Semantic,
    /// The parser could not map its result back to the source.
    SourceAlignment,
    /// The parser backend could not process the input.
    Backend,
    /// An uninterpreted detail, kept verbatim when supplied by a parser.
    #[allow(
        dead_code,
        reason = "Retains the ErrorText fallback for future parser details"
    )]
    Original(&'a str),
}

/// Editor status conditions from the UI shell specification.
#[allow(dead_code, reason = "Reserved for the GUI status line")]
pub(crate) enum Status<'a> {
    /// Idle or accepting input.
    Idle,
    /// Parsing is unavailable.
    ParserUnavailable,
    /// The parser could not start.
    ParserStartFailure(&'a str),
    /// The canvas could not be updated.
    CanvasUpdateFailure(&'a str),
    /// A position change could not be written to source.
    PositionUpdateFailure(&'a str),
    /// Size, color, or font size could not be written to source.
    StyleUpdateFailure(&'a str),
    /// A route change could not be written to source.
    RouteUpdateFailure(&'a str),
    /// The number of parsed statements not drawn.
    UnsupportedStatements(usize),
    /// Redrawing discarded edits that were not stored in the source.
    CanvasOnlyEditsLost,
}

impl Msg<'_> {
    /// Format the complete message in the chosen language.
    #[must_use]
    pub(crate) fn text(&self, lang: Lang) -> Cow<'static, str> {
        match (self, lang) {
            (
                Self::Syntax {
                    position,
                    ended,
                    fragment,
                    expected,
                },
                lang,
            ) => syntax(lang, *position, *ended, *fragment, expected).into(),
            (Self::UnsupportedDiagram, Lang::En) => {
                "The first line must be classDiagram or sequenceDiagram.".into()
            }
            (Self::UnsupportedDiagram, Lang::Ko) => {
                "첫 줄은 classDiagram 또는 sequenceDiagram이어야 합니다.".into()
            }
            (Self::ParserError { line, detail }, lang) => {
                let detail = detail.text(lang);
                match (line, lang) {
                    (None, _) => detail,
                    (Some(line), Lang::En) => format!("Line {line}: {detail}").into(),
                    (Some(line), Lang::Ko) => format!("{line}번째 줄: {detail}").into(),
                }
            }
            (Self::Status(status), lang) => status.text(lang),
            #[cfg(feature = "gui")]
            (Self::Gui(label), lang) => label.text(lang).into(),
            #[cfg(feature = "gui")]
            (
                Self::File {
                    operation,
                    path,
                    error,
                },
                lang,
            ) => operation.message(path, error.as_deref(), lang).into(),
            #[cfg(feature = "gui")]
            (Self::GuiStart(reason), Lang::En) => format!("Cannot start oxiuml: {reason}").into(),
            #[cfg(feature = "gui")]
            (Self::GuiStart(reason), Lang::Ko) => {
                format!("oxiuml을 시작하지 못했습니다: {reason}").into()
            }
            (Self::OutputExtension, Lang::En) => {
                "Use a PNG, JPG, SVG, or PDF file extension.".into()
            }
            (Self::OutputExtension, Lang::Ko) => {
                "PNG, JPG, SVG 또는 PDF 파일 확장자를 사용하세요.".into()
            }
            (Self::ExportScale, Lang::En) => {
                "Export scale must be a positive finite number.".into()
            }
            (Self::ExportScale, Lang::Ko) => "내보내기 배율은 양의 유한한 수여야 합니다.".into(),
            (Self::CannotWriteStdin, Lang::En) => {
                "--write requires a file, not standard input.".into()
            }
            (Self::CannotWriteStdin, Lang::Ko) => {
                "--write에는 표준 입력 대신 파일이 필요합니다.".into()
            }
            (Self::FilesWithCommand, Lang::En) => "Put file arguments after the subcommand.".into(),
            (Self::FilesWithCommand, Lang::Ko) => "파일 인수는 하위 명령 뒤에 입력하세요.".into(),
            (Self::ReadInput { file, reason }, Lang::En) => {
                format!("Cannot read '{file}': {reason}").into()
            }
            (Self::ReadInput { file, reason }, Lang::Ko) => {
                format!("'{file}'을(를) 읽을 수 없습니다: {reason}").into()
            }
            (Self::WriteOutput(reason), Lang::En) => {
                format!("Cannot write output: {reason}").into()
            }
            (Self::WriteOutput(reason), Lang::Ko) => {
                format!("출력을 쓸 수 없습니다: {reason}").into()
            }
        }
    }
}

impl ParserDetail<'_> {
    /// Format the detail without any prefix.
    fn text(&self, lang: Lang) -> Cow<'static, str> {
        match (self, lang) {
            (Self::InvalidLineEnding, Lang::En) => "Only LF line endings are allowed.",
            (Self::InvalidLineEnding, Lang::Ko) => r"줄바꿈은 \n만 허용한다",
            (Self::EntityMarkersExhausted, Lang::En) => {
                "Cannot find two unused entity markers in U+E000..U+F8FF."
            }
            (Self::EntityMarkersExhausted, Lang::Ko) => {
                "U+E000..U+F8FF에서 엔티티 표시 문자 두 개를 찾지 못했다"
            }
            (Self::Semantic, Lang::En) => "The code violates a rule of this diagram type.",
            (Self::Semantic, Lang::Ko) => "이 다이어그램 종류의 규칙에 맞지 않는 코드입니다.",
            (Self::SourceAlignment, Lang::En) => "Cannot match the diagram to its source code.",
            (Self::SourceAlignment, Lang::Ko) => "다이어그램을 원본 코드와 맞출 수 없습니다.",
            (Self::Backend, Lang::En) => "The parser could not process the code.",
            (Self::Backend, Lang::Ko) => "파서가 코드를 처리하지 못했습니다.",
            (Self::Original(text), _) => return (*text).to_owned().into(),
        }
        .into()
    }
}

impl Status<'_> {
    /// Format a single editor status line.
    fn text(&self, lang: Lang) -> Cow<'static, str> {
        match (self, lang) {
            (Self::Idle, Lang::En | Lang::Ko) => " ".into(),
            (Self::ParserUnavailable, Lang::En) => "The parser is not available.".into(),
            (Self::ParserUnavailable, Lang::Ko) => "파서를 사용할 수 없다".into(),
            (Self::ParserStartFailure(reason), Lang::En) => {
                format!("Cannot start the parser: {reason}").into()
            }
            (Self::ParserStartFailure(reason), Lang::Ko) => {
                format!("파서를 시작하지 못했다: {reason}").into()
            }
            (Self::CanvasUpdateFailure(reason), Lang::En) => {
                format!("Cannot update the canvas: {reason}").into()
            }
            (Self::CanvasUpdateFailure(reason), Lang::Ko) => {
                format!("캔버스 반영 실패: {reason}").into()
            }
            (Self::PositionUpdateFailure(reason), Lang::En) => {
                format!("Cannot write the new position to the code: {reason}").into()
            }
            (Self::PositionUpdateFailure(reason), Lang::Ko) => {
                format!("옮긴 위치를 코드에 적지 못했다: {reason}").into()
            }
            (Self::StyleUpdateFailure(reason), Lang::En) => {
                format!("Cannot write the new size, color, or font size to the code: {reason}")
                    .into()
            }
            (Self::StyleUpdateFailure(reason), Lang::Ko) => {
                format!("바꾼 크기·색·글자 크기를 코드에 적지 못했다: {reason}").into()
            }
            (Self::RouteUpdateFailure(reason), Lang::En) => {
                format!("Cannot write the new route to the code: {reason}").into()
            }
            (Self::RouteUpdateFailure(reason), Lang::Ko) => {
                format!("바꾼 선 경로를 코드에 적지 못했다: {reason}").into()
            }
            (Self::UnsupportedStatements(count), Lang::En) => {
                format!("Statements not drawn: {count}").into()
            }
            (Self::UnsupportedStatements(count), Lang::Ko) => {
                format!("그리지 않은 문장 {count}개").into()
            }
            (Self::CanvasOnlyEditsLost, Lang::En) => {
                "Redrawing the diagram discarded canvas-only edits.".into()
            }
            (Self::CanvasOnlyEditsLost, Lang::Ko) => {
                "다이어그램을 다시 그려 캔버스에서만 바꾼 내용이 사라졌습니다.".into()
            }
        }
    }
}

/// Format the four syntax forms and the optional position and EOF prefixes.
fn syntax(
    lang: Lang,
    position: Option<Pos>,
    ended: bool,
    fragment: Option<&str>,
    expected: &[TokenClass],
) -> String {
    let terms = expected_terms(expected, lang);
    let expected = (!terms.is_empty()).then_some(terms.as_str());
    let prefix = position.map_or_else(String::new, |pos| {
        let (line, column) = (pos.line, pos.col.saturating_add(1));
        match lang {
            Lang::En => format!("Line {line}, column {column}: "),
            Lang::Ko => format!("{line}번째 줄 {column}칸: "),
        }
    });
    let eof = if ended {
        match lang {
            Lang::En => "The code ends too early. ",
            Lang::Ko => "코드가 중간에 끝났습니다. ",
        }
    } else {
        ""
    };
    match (lang, fragment, expected) {
        (Lang::En, Some(fragment), Some(terms)) => {
            format!("{prefix}{eof}Expected {terms} after '{fragment}'.")
        }
        (Lang::En, Some(fragment), None) => {
            format!("{prefix}{eof}Cannot read the code after '{fragment}'.")
        }
        (Lang::En, None, Some(terms)) => format!("{prefix}{eof}Expected {terms} here."),
        (Lang::En, None, None) => format!("{prefix}{eof}Cannot read this part of the code."),
        (Lang::Ko, Some(fragment), Some(terms)) => {
            let particle = subject_particle(terms);
            format!("{prefix}{eof}'{fragment}' 다음에 {terms}{particle} 와야 합니다.")
        }
        (Lang::Ko, Some(fragment), None) => {
            format!("{prefix}{eof}'{fragment}' 다음을 이해하지 못했습니다.")
        }
        (Lang::Ko, None, Some(terms)) => {
            let particle = subject_particle(terms);
            format!("{prefix}{eof}여기에는 {terms}{particle} 와야 합니다.")
        }
        (Lang::Ko, None, None) => format!("{prefix}{eof}이 부분을 이해하지 못했습니다."),
    }
}

/// Translate the first three distinct terms, preserving parser order.
fn expected_terms(tokens: &[TokenClass], lang: Lang) -> String {
    let mut terms = Vec::new();
    for term in tokens
        .iter()
        .filter_map(|&token| expected_term(token, lang))
    {
        if !terms.contains(&term) {
            terms.push(term);
            if terms.len() == 3 {
                break;
            }
        }
    }
    terms.join(match lang {
        Lang::En => " or ",
        Lang::Ko => " 또는 ",
    })
}

/// Translate one of the token classes recognized by the original hint table.
fn expected_term(token: TokenClass, lang: Lang) -> Option<&'static str> {
    use TokenClass as T;

    Some(match (token, lang) {
        (T::Name, Lang::En) => "a name",
        (T::Name, Lang::Ko) => "이름",
        (T::Newline, Lang::En) => "a line break",
        (T::Newline, Lang::Ko) => "줄바꿈",
        (T::Eof, Lang::En) => "the end of the code",
        (T::Eof, Lang::Ko) => "코드 끝",
        (T::Line, Lang::En | Lang::Ko) => "'--'",
        (T::DottedLine, Lang::En | Lang::Ko) => "'..'",
        (T::RelationEnd, Lang::En) => "a relation end symbol (<|, *, o, >, ())",
        (T::RelationEnd, Lang::Ko) => "관계 끝 기호(<|, *, o, >, ())",
        (T::StructStart, Lang::En | Lang::Ko) => "'{'",
        (T::StructStop, Lang::En | Lang::Ko) => "'}'",
        (T::Arrow, Lang::En) => "an arrow such as ->>",
        (T::Arrow, Lang::Ko) => "화살표(->> 등)",
        (T::Text, Lang::En) => "text after ':'",
        (T::Text, Lang::Ko) => "':' 뒤 글",
        (T::End, Lang::En | Lang::Ko) => "end",
        (T::Member, Lang::En) => "a member",
        (T::Member, Lang::Ko) => "멤버",
        (T::Minus | T::ClassDiagram | T::SequenceDiagram | T::Other, Lang::En | Lang::Ko) => {
            return None;
        }
    })
}

/// Choose the Korean subject particle by the final Hangul syllable, if any.
pub(super) fn subject_particle(terms: &str) -> &'static str {
    match terms.chars().next_back() {
        Some(c @ '가'..='힣') if (u32::from(c) - u32::from('가')).is_multiple_of(28) => "가",
        Some('가'..='힣') => "이",
        _ => "이(가)",
    }
}

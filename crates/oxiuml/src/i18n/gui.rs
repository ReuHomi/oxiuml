use oxiuml_sync::SyncError;

use super::Lang;

/// Reason a canvas edit could not be written to Mermaid source.
#[derive(Debug)]
pub(crate) enum WritebackError {
    InvalidSource,
    InvalidCanvasText,
    SizeLimit,
    Sync(SyncError),
}

impl From<SyncError> for WritebackError {
    fn from(error: SyncError) -> Self {
        Self::Sync(error)
    }
}

impl WritebackError {
    pub(crate) fn text(&self, lang: Lang) -> &'static str {
        let (en, ko) = match self {
            Self::InvalidSource => (
                "The source is not valid Mermaid.",
                "Mermaid 코드가 올바르지 않습니다.",
            ),
            Self::InvalidCanvasText => (
                "The canvas text is not valid Mermaid.",
                "캔버스 텍스트가 올바른 Mermaid 코드가 아닙니다.",
            ),
            Self::SizeLimit => return Label::SizeLimit.text(lang),
            Self::Sync(error) => match error {
                SyncError::LineEndings => (
                    "The source must use LF line endings.",
                    "코드에는 LF 줄바꿈만 사용할 수 있습니다.",
                ),
                SyncError::MissingDeclaration => (
                    "Cannot find where to insert a directive.",
                    "지시문을 삽입할 위치를 찾을 수 없습니다.",
                ),
                SyncError::InvalidTarget => (
                    "The target does not support this edit.",
                    "이 대상에는 해당 편집을 적용할 수 없습니다.",
                ),
                SyncError::InvalidValue => (
                    "The value cannot be written as a Mermaid directive.",
                    "이 값을 Mermaid 지시문으로 쓸 수 없습니다.",
                ),
                SyncError::StaleParse => (
                    "The diagram no longer matches the source.",
                    "다이어그램이 현재 코드와 일치하지 않습니다.",
                ),
                SyncError::InvalidRange => (
                    "The source edit range is invalid.",
                    "코드 편집 범위가 올바르지 않습니다.",
                ),
            },
        };
        match lang {
            Lang::En => en,
            Lang::Ko => ko,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Label {
    File,
    Edit,
    View,
    Settings,
    Help,
    New,
    Open,
    Save,
    SaveAs,
    Export,
    ExportMore,
    ExportAs,
    Close,
    ConfirmSave,
    DiscardSource,
    Cancel,
    DiscardCanvas,
    Exit,
    Recent,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Delete,
    Group,
    Ungroup,
    Zoom,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Language,
    English,
    Korean,
    About,
    Credit,
    Repository,
    Editor,
    ToggleEditor,
    Search,
    SearchHint,
    FontSize,
    DefaultSize,
    ResetRoute,
    Foreground,
    Background,
    Default,
    Align,
    Left,
    Right,
    Top,
    Bottom,
    Layer,
    ToBack,
    ToFront,
    OpenTitle,
    SaveTitle,
    ExportTitle,
    MermaidFilter,
    PngFilter,
    JpgFilter,
    SvgFilter,
    PdfFilter,
    AllFiles,
    AccessError,
    ReplaceFile,
    SaveTargetOpen,
    SaveConflict,
    ReloadFromDisk,
    SaveElsewhere,
    Overwrite,
    RecoverQuestion,
    Recover,
    DiscardRecovery,
    NewDiagram,
    EmptyExport,
    MmdOnly,
    SizeLimit,
    SizeCapped,
    InsufficientSpacing,
    TooLargeImage,
    Startup1,
    Startup2,
    Startup3,
    Startup4,
    Startup5,
}

impl Label {
    #[allow(clippy::too_many_lines, reason = "exhaustive bilingual catalogue")]
    pub(crate) fn text(self, lang: Lang) -> &'static str {
        let (en, ko) = match self {
            Self::File => ("File", "File"),
            Self::Edit => ("Edit", "Edit"),
            Self::View => ("View", "보기"),
            Self::Settings => ("Settings", "설정"),
            Self::Help => ("Help", "Help"),
            Self::New => ("New", "New"),
            Self::Open => ("Open...", "열기..."),
            Self::Save => ("Save as MMD", "MMD로 저장"),
            Self::SaveAs => ("Save MMD as...", "MMD로 다른 이름으로 저장..."),
            Self::Export => ("Export PNG, JPG, SVG, or PDF...", "PNG·JPG로 내보내기..."),
            Self::ExportMore => ("Export...", "Export..."),
            Self::ExportAs => ("Export as...", "Export as..."),
            Self::Close => ("Close", "Close"),
            Self::ConfirmSave => ("Save", "저장"),
            Self::DiscardSource => ("Don't Save", "저장 안 함"),
            Self::Cancel => ("Cancel", "취소"),
            Self::DiscardCanvas => ("Close Without Saving", "저장하지 않고 닫기"),
            Self::Exit => ("Exit", "Exit"),
            Self::Recent => ("Recent files", "Recent files"),
            Self::Undo => ("Undo", "실행 취소"),
            Self::Redo => ("Redo", "다시 실행"),
            Self::Cut => ("Cut", "잘라내기"),
            Self::Copy => ("Copy", "복사"),
            Self::Paste => ("Paste", "붙여넣기"),
            Self::SelectAll => ("Select All", "모두 선택"),
            Self::Delete => ("Delete", "삭제"),
            Self::Group => ("Group", "그룹 만들기"),
            Self::Ungroup => ("Ungroup", "그룹 풀기"),
            Self::Zoom => ("Zoom:", "Zoom:"),
            Self::ZoomIn => ("Zoom In", "확대"),
            Self::ZoomOut => ("Zoom Out", "축소"),
            Self::ZoomReset => ("100%", "100%"),
            Self::Language => ("Language", "언어"),
            Self::English => ("English", "English"),
            Self::Korean => ("한국어", "한국어"),
            Self::About => ("About oxiuml", "oxiuml 정보"),
            Self::Credit => (
                "Rust rewrite of easy-uml, based on UMLet · GPL v3",
                "UMLet 기반 easy-uml의 Rust 구현 · GPL v3",
            ),
            Self::Repository => ("easy-uml repository", "easy-uml 저장소"),
            Self::Editor => ("Mermaid code", "Mermaid 코드"),
            Self::ToggleEditor => ("Toggle Code Editor", "코드 편집기 표시 전환"),
            Self::Search => ("Search:", "Search:"),
            Self::SearchHint => ("Find diagram text", "다이어그램 글 찾기"),
            Self::FontSize => ("Font Size", "글자 크기"),
            Self::DefaultSize => ("14 (default)", "14 (기본)"),
            Self::ResetRoute => ("Reset to Automatic Route", "선 자동 경로로"),
            Self::Foreground => ("Set foreground color", "글자 및 선 색"),
            Self::Background => ("Set background color", "배경 색"),
            Self::Default => ("default", "기본값"),
            Self::Align => ("Align", "정렬"),
            Self::Left => ("Left", "왼쪽"),
            Self::Right => ("Right", "오른쪽"),
            Self::Top => ("Top", "위쪽"),
            Self::Bottom => ("Bottom", "아래쪽"),
            Self::Layer => ("Layer", "레이어"),
            Self::ToBack => ("to back (layer -1)", "뒤로 (레이어 -1)"),
            Self::ToFront => ("to front (layer +1)", "앞으로 (레이어 +1)"),
            Self::OpenTitle => ("Open", "열기"),
            Self::SaveTitle => ("Save Mermaid Code", "Mermaid 코드 저장"),
            Self::ExportTitle => ("Export Diagram", "PNG·JPG로 내보내기"),
            Self::MermaidFilter => ("Mermaid code (*.mmd)", "Mermaid 코드 (*.mmd)"),
            Self::PngFilter => ("PNG image (*.png)", "PNG 그림 (*.png)"),
            Self::JpgFilter => ("JPG image (*.jpg)", "JPG 그림 (*.jpg)"),
            Self::SvgFilter => ("SVG image (*.svg)", "SVG 그림 (*.svg)"),
            Self::PdfFilter => ("PDF document (*.pdf)", "PDF 문서 (*.pdf)"),
            Self::AllFiles => ("All files", "모든 파일"),
            Self::AccessError => ("File error", "파일 오류"),
            Self::ReplaceFile => (
                "The file already exists.\nReplace it?",
                "파일명이(가) 이미 있습니다.\n바꾸시겠습니까?",
            ),
            Self::SaveTargetOpen => (
                "This file is already open in another tab.",
                "이 파일은 이미 다른 탭에서 열려 있습니다.",
            ),
            Self::SaveConflict => (
                "The file changed on disk. Reloading discards edits in this tab. Overwriting replaces the disk version.",
                "디스크의 파일이 변경되었습니다. 다시 읽으면 이 탭의 편집 내용이 사라집니다. 덮어쓰면 디스크의 파일을 바꿉니다.",
            ),
            Self::ReloadFromDisk => ("Reload from Disk", "디스크에서 다시 읽기"),
            Self::SaveElsewhere => ("Save As…", "다른 이름으로 저장…"),
            Self::Overwrite => ("Overwrite", "덮어쓰기"),
            Self::RecoverQuestion => (
                "oxiuml did not close correctly. There is unsaved Mermaid code for these diagrams.\nRecover it?",
                "oxiuml이 정상적으로 종료되지 않았습니다. 다음 다이어그램에 저장하지 않은 Mermaid 코드가 있습니다.\n복구하시겠습니까?",
            ),
            Self::Recover => ("Recover", "복구"),
            Self::DiscardRecovery => ("Discard", "버리기"),
            Self::NewDiagram => ("New diagram", "새 다이어그램"),
            Self::EmptyExport => (
                "There is no diagram to export. Enter code to draw a diagram first.",
                "내보낼 그림이 없습니다. 먼저 코드를 입력해 그림을 그려 주세요.",
            ),
            Self::MmdOnly => ("Only .mmd files are supported.", ".mmd 파일만 지원합니다."),
            Self::SizeLimit => (
                "The Mermaid source exceeds 5 MiB.",
                "Mermaid 코드가 5 MiB를 초과합니다.",
            ),
            Self::SizeCapped => (
                "Box size was limited to 10,000 pixels.",
                "상자 크기를 10,000픽셀로 제한했습니다.",
            ),
            Self::InsufficientSpacing => (
                "Fixed participant positions leave too little space.",
                "고정된 참가자 사이의 공간이 부족합니다.",
            ),
            Self::TooLargeImage => (
                "The diagram is too large to export as an image.",
                "다이어그램이 너무 커서 그림으로 내보낼 수 없습니다.",
            ),
            Self::Startup1 => (
                "Enter Mermaid class or sequence code on the left. The diagram appears on the canvas.",
                "왼쪽 코드창에 Mermaid 클래스·시퀀스 다이어그램 코드를 쓰면 캔버스에 그려집니다.",
            ),
            Self::Startup2 => (
                "Drag a box on the canvas to record its position in a %% @layout line.",
                "캔버스에서 상자를 끌어 옮기면 위치가 코드에 %% @layout 줄로 적힙니다.",
            ),
            Self::Startup3 => (
                "Right-click for color, font size, alignment, and layers.",
                "오른쪽 클릭: 색, 글자 크기, 정렬, 레이어",
            ),
            Self::Startup4 => (
                "Ctrl+S Save (.mmd) · Ctrl+O Open · Ctrl+E Export (Cmd on Mac)",
                "Ctrl+S 저장(.mmd) · Ctrl+O 열기 · Ctrl+E PNG·JPG로 내보내기 (Mac은 Cmd)",
            ),
            Self::Startup5 => (
                "Code examples: https://github.com/ReuHomi/easy-uml",
                "예시 코드: https://github.com/ReuHomi/easy-uml",
            ),
        };
        match lang {
            Lang::En => en,
            Lang::Ko => ko,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum CloseQuestion {
    Source,
    Canvas,
}

impl CloseQuestion {
    pub(crate) fn message(self, name: Option<&str>, lang: Lang) -> String {
        match (self, name, lang) {
            (Self::Source, Some(name), Lang::En) => format!("Save the changes to {name}?"),
            (Self::Source, Some(name), Lang::Ko) => {
                format!("변경 내용을 {name}에 저장하시겠습니까?")
            }
            (Self::Source, None, Lang::En) => {
                "This new diagram has no saved file.\nSave the changes?".into()
            }
            (Self::Source, None, Lang::Ko) => {
                "아직 파일로 저장하지 않은 새 다이어그램입니다.\n변경 내용을 저장하시겠습니까?"
                    .into()
            }
            (Self::Canvas, name, Lang::En) => {
                let name = name.unwrap_or("this new diagram");
                format!(
                    "There are direct canvas edits in {name}.\n(For example, box colors or sizes, added or deleted elements, or line shapes.)\n\nAn .mmd file stores only the Mermaid code. You lose these edits if you close the diagram.\n\nTo keep a copy of the current diagram, select Cancel.\nUse File > Export (Ctrl+E) to save the diagram to a file."
                )
            }
            (Self::Canvas, name, Lang::Ko) => {
                let name = name.unwrap_or("이 새 다이어그램");
                format!(
                    "{name}에 캔버스에서 직접 바꾼 내용이 있습니다.\n(상자의 색·크기, 직접 추가하거나 지운 요소, 선 모양 등)\n\n.mmd 파일에는 Mermaid 코드만 저장되므로 이 내용은 닫으면 사라집니다.\n\n지금 보이는 그림이 필요하면 [취소]를 누른 뒤\nFile > PNG·JPG로 내보내기(Ctrl+E)로 그림 파일을 저장하세요."
                )
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum FileOperation {
    Open,
    Save,
    Export,
}

impl FileOperation {
    pub(super) fn message(self, path: &str, error: Option<&str>, lang: Lang) -> String {
        let prefix = match (self, error.is_some(), lang) {
            (Self::Open, false, Lang::En) => "Opened",
            (Self::Open, false, Lang::Ko) => "열었습니다",
            (Self::Save, false, Lang::En) => "Saved",
            (Self::Save, false, Lang::Ko) => "저장했습니다",
            (Self::Export, false, Lang::En) => "Exported",
            (Self::Export, false, Lang::Ko) => "내보냈습니다",
            (Self::Open, true, Lang::En) => "Cannot open the file",
            (Self::Open, true, Lang::Ko) => "파일을 열 수 없습니다",
            (Self::Save, true, Lang::En) => "Cannot save the file",
            (Self::Save, true, Lang::Ko) => "파일을 저장할 수 없습니다",
            (Self::Export, true, Lang::En) => "Cannot export the diagram",
            (Self::Export, true, Lang::Ko) => "그림을 내보낼 수 없습니다",
        };
        error.map_or_else(
            || format!("{prefix}: {path}"),
            |reason| format!("{prefix}: {path}\n{reason}"),
        )
    }
}

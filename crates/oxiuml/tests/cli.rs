//! Exercise the built binary against the original schema-1 contract fixtures.

use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};

use serde_json::Value;

fn cli() -> Command {
    let mut cli = Command::new(env!("CARGO_BIN_EXE_oxiuml"));
    cli.env_remove("OXIUML_LANG");
    cli
}

fn fixture_dir() -> &'static Path {
    Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/design/ref/contracts"
    ))
}

fn golden(name: &str, code: i32) {
    let path = fixture_dir().join(name).with_extension("mmd");
    let expected: Value =
        serde_json::from_slice(&fs::read(path.with_extension("json")).unwrap()).unwrap();
    for format in [None, Some("--pretty")] {
        let output = cli().arg("parse").arg(&path).args(format).output().unwrap();
        assert_eq!(output.status.code(), Some(code), "{name}");
        let actual: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(actual, expected, "{name}");
        assert!(output.stdout.ends_with(b"\n"));
        assert_eq!(
            output.stdout.strip_suffix(b"\n").unwrap().contains(&b'\n'),
            format.is_some()
        );
        assert_eq!(output.stderr.is_empty(), code == 0, "{name}");
    }
    let output = cli().arg("check").arg(path).output().unwrap();
    assert_eq!(output.status.code(), Some(code), "{name}");
    assert!(output.stdout.is_empty(), "{name}");
    assert_eq!(output.stderr.is_empty(), code == 0, "{name}");
}

macro_rules! fixtures {
    ($($test:ident: $name:literal, $code:literal);+ $(;)?) => {$ (
        #[test]
        fn $test() { golden($name, $code); }
    )+};
}

fixtures! {
    class_basic: "01-class-basic", 0;
    class_relations: "02-class-relations", 0;
    class_duplicate: "03-class-duplicate", 0;
    class_extras: "04-class-extras", 0;
    class_namespace: "05-class-namespace", 0;
    seq_basic: "06-seq-basic", 0;
    seq_blocks: "07-seq-blocks", 0;
    error_class: "08-error-class", 1;
    error_unknown: "09-error-unknown", 1;
    class_lollipop: "10-class-lollipop", 0;
    class_inline_style: "11-class-inline-style", 0;
}

#[test]
fn first_diagnostic_matches_both_languages() {
    for (name, line_col, en, ko) in [
        (
            "08-error-class",
            "5:10",
            "Expected '--' or '..' after '<|'.",
            "'<|' 다음에 '--' 또는 '..'이(가) 와야 합니다.",
        ),
        (
            "09-error-unknown",
            "1:1",
            "The first line must be classDiagram or sequenceDiagram.",
            "첫 줄은 classDiagram 또는 sequenceDiagram이어야 합니다.",
        ),
    ] {
        let path = fixture_dir().join(name).with_extension("mmd");
        for (lang, expected) in [("en", en), ("ko", ko)] {
            let output = cli()
                .args(["check", "--lang", lang])
                .arg(&path)
                .output()
                .unwrap();
            assert_eq!(output.status.code(), Some(1));
            assert_eq!(
                String::from_utf8(output.stderr)
                    .unwrap()
                    .lines()
                    .next()
                    .unwrap(),
                format!("{}:{line_col}: {expected}", path.display())
            );
        }
    }
}

#[test]
fn environment_language_is_a_default_that_the_flag_can_override() {
    let path = fixture_dir().join("09-error-unknown.mmd");
    let run = |args: &[&str]| {
        let output = cli()
            .env("OXIUML_LANG", "ko")
            .arg("check")
            .arg(&path)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        String::from_utf8(output.stderr).unwrap()
    };
    assert!(run(&[]).contains("첫 줄은"));
    assert!(run(&["--lang", "en"]).contains("The first line"));
}

#[test]
fn quiet_keeps_parse_json_and_exit_status_without_human_diagnostics() {
    let path = fixture_dir().join("08-error-class.mmd");
    for action in ["check", "parse"] {
        let output = cli().args(["--quiet", action]).arg(&path).output().unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert_eq!(output.stderr.as_slice(), b"");
        if action == "parse" {
            let actual: Value = serde_json::from_slice(&output.stdout).unwrap();
            let expected: Value =
                serde_json::from_slice(&fs::read(path.with_extension("json")).unwrap()).unwrap();
            assert_eq!(actual, expected);
        } else {
            assert_eq!(output.stdout.as_slice(), b"");
        }
    }
}

fn with_stdin(args: &[&str], input: &[u8]) -> Output {
    let mut child = cli()
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn dash_reads_stdin_and_normalizes_windows_line_endings() {
    let output = with_stdin(
        &["parse", "-", "--pretty"],
        b"classDiagram\r\n  class A\r\n",
    );
    assert!(output.status.success());
    assert_eq!(output.stderr.as_slice(), b"");
    let model: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(model["classes"][0]["name"], "A");
    let output = with_stdin(&["check", "-"], b"flowchart TD\n");
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(output.stderr).unwrap().trim_end(),
        "-:1:1: The first line must be classDiagram or sequenceDiagram."
    );
}

fn oversized_mermaid_input() -> Vec<u8> {
    const LIMIT: usize = 5 * 1024 * 1024;
    // A distinct syntax failure if the input ever reaches the parser.
    let mut source = b"flowchart TD\n".to_vec();
    source.resize(LIMIT + 1, b'x');
    source
}

#[test]
fn ox12_parse_rejects_file_over_five_mib() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("oversized.mmd");
    fs::write(&path, oversized_mermaid_input()).unwrap();
    let output = cli().arg("parse").arg(&path).output().unwrap();
    assert_eq!(output.status.code(), Some(3));
    assert!(output.stdout.is_empty());
}

#[test]
fn ox12_parse_rejects_stdin_over_five_mib() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("oversized.mmd");
    fs::write(&path, oversized_mermaid_input()).unwrap();
    // Use file-backed stdin so early rejection cannot break a pipe writer.
    let output = cli()
        .args(["parse", "-"])
        .stdin(fs::File::open(path).unwrap())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(3));
    assert!(output.stdout.is_empty());
}

#[test]
fn render_writes_scaled_png_jpg_and_svg() {
    let temp = tempfile::tempdir().unwrap();
    let file = fixture_dir().join("01-class-basic.mmd");
    let mut widths = Vec::new();
    for (extension, scale, signature) in [
        ("png", "1", b"\x89PNG\r\n\x1a\n".as_slice()),
        ("PNG", "2", b"\x89PNG\r\n\x1a\n".as_slice()),
        ("JPEG", "1", b"\xff\xd8\xff".as_slice()),
    ] {
        let target = temp.path().join(format!("result-{scale}.{extension}"));
        let output = cli()
            .arg("render")
            .arg(&file)
            .arg("-o")
            .arg(&target)
            .args(["--scale", scale])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let bytes = fs::read(target).unwrap();
        assert!(bytes.starts_with(signature));
        if extension.eq_ignore_ascii_case("png") {
            widths.push(u32::from_be_bytes(bytes[16..20].try_into().unwrap()));
        }
    }
    assert!(widths[0] > 50);
    assert_eq!(widths[1], widths[0] * 2);
    let output = with_stdin(&["render", "-", "-o", "-"], b"classDiagram\nclass A\n");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8(output.stdout).unwrap().contains("<svg"));
}

#[test]
fn render_pdf_writes_a_pdf_document() {
    let temp = tempfile::tempdir().unwrap();
    let file = fixture_dir().join("01-class-basic.mmd");
    let target = temp.path().join("result.PDF");
    let output = cli()
        .arg("render")
        .arg(file)
        .arg("-o")
        .arg(&target)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(fs::read(target).unwrap().starts_with(b"%PDF-"));
}

#[test]
fn layout_prints_elements_and_writes_positions_idempotently() {
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("sequence.mmd");
    let source = "sequenceDiagram\nparticipant A\nparticipant B\nA->>B: Ping\n";
    fs::write(&file, source).unwrap();
    let run = |write| cli().arg("layout").arg(&file).args(write).output().unwrap();
    let read = run(None);
    assert!(
        read.status.success(),
        "{}",
        String::from_utf8_lossy(&read.stderr)
    );
    let elements: Value = serde_json::from_slice(&read.stdout).unwrap();
    assert!(elements.as_array().unwrap().len() >= 3);
    assert_eq!(fs::read_to_string(&file).unwrap(), source);
    let write = run(Some("--write"));
    assert!(
        write.status.success(),
        "{}",
        String::from_utf8_lossy(&write.stderr)
    );
    assert_eq!(write.stdout, read.stdout);
    let saved = fs::read_to_string(&file).unwrap();
    assert!(saved.contains("%% @layout A ") && saved.contains("%% @layout B "));
    assert_eq!(run(Some("--write")).stdout, read.stdout);
    assert_eq!(fs::read_to_string(&file).unwrap(), saved);
}

#[test]
fn render_reports_usage_diagnostics_and_io_statuses() {
    let invalid = with_stdin(&["render", "-", "-o", "-", "--scale", "0"], b"");
    assert_eq!(invalid.status.code(), Some(2));
    let syntax = with_stdin(&["render", "-", "-o", "-"], b"flowchart TD\n");
    assert_eq!(syntax.status.code(), Some(1));
    assert_eq!(syntax.stdout, b"");
    let missing = cli()
        .arg("render")
        .arg(fixture_dir().join("absent.mmd"))
        .args(["-o", "-"])
        .output()
        .unwrap();
    assert_eq!(missing.status.code(), Some(3));
}

#[test]
fn missing_input_and_invalid_utf8_are_io_failures() {
    let path = fixture_dir().join("missing-file.mmd");
    let output = cli()
        .args(["parse", "--lang", "ko"])
        .arg(&path)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(3));
    assert_eq!(output.stdout.as_slice(), b"");
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("읽을 수 없습니다")
    );
    let output = with_stdin(&["check", "-"], &[0xff]);
    assert_eq!(output.status.code(), Some(3));
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("Cannot read '-'")
    );
}

#[test]
fn help_version_and_usage_have_distinct_exit_status() {
    // GUI builds open a window for the first and last cases rather than printing help.
    let help_invocations: &[&[&str]] = if cfg!(feature = "gui") {
        &[&["--help"]]
    } else {
        &[&[], &["--help"], &["file.mmd"]]
    };
    for &args in help_invocations {
        let output = cli().args(args).output().unwrap();
        assert!(output.status.success());
        let help = String::from_utf8(output.stdout).unwrap();
        for term in [
            "Usage:",
            "check",
            "parse",
            "render",
            "layout",
            "--lang",
            "--quiet",
            "--help",
            "--version",
        ] {
            assert!(help.contains(term), "missing {term} in {help}");
        }
    }
    for args in [["--version"].as_slice(), ["check", "--version"].as_slice()] {
        let output = cli().args(args).output().unwrap();
        assert!(output.status.success());
        assert!(
            String::from_utf8(output.stdout)
                .unwrap()
                .contains(env!("CARGO_PKG_VERSION"))
        );
    }
    for args in [
        ["check"].as_slice(),
        ["--lang", "fr"].as_slice(),
        ["--lang", "ko", "gui-file.mmd", "check", "-"].as_slice(),
    ] {
        let output = cli().args(args).output().unwrap();
        assert_eq!(output.status.code(), Some(2));
        assert_ne!(output.stderr.as_slice(), b"");
    }
}

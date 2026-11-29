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
        "/../../_ref/easy-uml/docs/contracts/examples"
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

#[test]
fn placeholders_accept_the_documented_options_and_are_localized() {
    for args in [
        ["render", "-", "-o", "out.svg", "--scale", "2"].as_slice(),
        ["layout", "-", "--write"].as_slice(),
    ] {
        for lang in ["en", "ko"] {
            let output = cli().args(args).args(["--lang", lang]).output().unwrap();
            assert_eq!(output.status.code(), Some(2));
            assert_eq!(output.stdout.as_slice(), b"");
            let command = args[0];
            let expected = if lang == "ko" {
                format!("'{command}' 명령은 아직 구현되지 않았습니다.")
            } else {
                format!("'{command}' is not implemented yet.")
            };
            assert_eq!(
                String::from_utf8(output.stderr).unwrap().trim_end(),
                expected
            );
        }
    }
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

//! oxiuml: command line interface and GUI.
#![forbid(unsafe_code)]

mod cli;
mod commands;
mod diagnostics;
mod i18n;

use std::{
    io::{self, Write},
    process::ExitCode,
};

use clap::Parser;

use cli::{Cli, Failure};
use i18n::{Lang, Msg};

fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(error) => {
            if let Err(source) = error.print() {
                return report_failure(Failure::WriteOutput(source), Lang::default());
            }
            return if error.use_stderr() {
                ExitCode::from(2)
            } else {
                ExitCode::SUCCESS
            };
        }
    };
    match cli.run() {
        Ok(outcome) => outcome.exit_code(),
        Err(failure) => report_failure(failure, cli.lang),
    }
}

/// Handle a failure at the process boundary, preserving its exit code and cause.
fn report_failure(failure: Failure<'_>, lang: Lang) -> ExitCode {
    let status = failure.exit_code();
    let message = match failure {
        Failure::NotImplemented(command) => Msg::NotImplemented(command).text(lang),
        Failure::FilesWithCommand => Msg::FilesWithCommand.text(lang),
        Failure::ReadInput { file, source } => Msg::ReadInput {
            file: &file.to_string_lossy(),
            reason: &format!("{:#}", anyhow::Error::new(source)),
        }
        .text(lang),
        Failure::WriteOutput(source) => output_error(&anyhow::Error::new(source), lang),
        Failure::JsonOutput(source) => output_error(&anyhow::Error::new(source), lang),
    };
    let _ = writeln!(io::stderr().lock(), "{message}");
    status
}

/// Preserve the error chain from serialization or writing when showing the cause.
fn output_error(error: &anyhow::Error, lang: Lang) -> std::borrow::Cow<'static, str> {
    Msg::WriteOutput(&format!("{error:#}")).text(lang)
}

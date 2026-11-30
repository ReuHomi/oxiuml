//! oxiuml: command line interface and GUI.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![deny(unsafe_code)]

#[cfg(feature = "gui")]
mod app;
mod cli;
mod commands;
mod console;
mod diagnostics;
mod export;
mod i18n;
#[cfg(feature = "gui")]
mod startup;
mod storage;

use std::{
    io::{self, Write},
    process::ExitCode,
};

#[cfg(not(feature = "gui"))]
use clap::Parser;
#[cfg(feature = "gui")]
use clap::{CommandFactory, FromArgMatches, parser::ValueSource};

use cli::{Cli, Failure};
use i18n::{Lang, Msg};

fn main() -> ExitCode {
    #[cfg(feature = "gui")]
    startup::begin();
    console::attach_parent_if_cli(&std::env::args_os().collect::<Vec<_>>());
    let cli = match parse_cli() {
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

#[cfg(feature = "gui")]
fn parse_cli() -> Result<Cli, clap::Error> {
    let mut matches = Cli::command().try_get_matches()?;
    let explicit = matches.value_source("lang") != Some(ValueSource::DefaultValue);
    let mut cli = Cli::from_arg_matches_mut(&mut matches)?;
    cli.gui_language = explicit.then_some(cli.lang);
    Ok(cli)
}

#[cfg(not(feature = "gui"))]
fn parse_cli() -> Result<Cli, clap::Error> {
    Cli::try_parse()
}

/// Handle a failure at the process boundary, preserving its exit code and cause.
fn report_failure(failure: Failure<'_>, lang: Lang) -> ExitCode {
    let status = failure.exit_code();
    let message = match failure {
        Failure::OutputExtension => Msg::OutputExtension.text(lang),
        Failure::ExportScale => Msg::ExportScale.text(lang),
        Failure::CannotWriteStdin => Msg::CannotWriteStdin.text(lang),
        Failure::FilesWithCommand => Msg::FilesWithCommand.text(lang),
        #[cfg(feature = "gui")]
        Failure::Gui(reason) => Msg::GuiStart(&reason).text(lang),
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

//! Command-line arguments and subcommand dispatch.

use std::{io, path::PathBuf, process::ExitCode};

#[cfg(not(feature = "gui"))]
use clap::CommandFactory;
use clap::{Parser, Subcommand};

use crate::{
    commands::{check, draw, parse},
    i18n::Lang,
};

/// Command line for the UML application.
#[derive(Parser)]
#[command(
    version,
    about,
    bin_name = "oxiuml",
    override_usage = "oxiuml [OPTIONS] [FILES]...\n       oxiuml [OPTIONS] <COMMAND>",
    propagate_version = true,
    subcommand_precedence_over_arg = true
)]
pub(crate) struct Cli {
    /// Language for human-readable messages.
    #[arg(
        long,
        global = true,
        env = "OXIUML_LANG",
        default_value = "en",
        value_name = "en|ko"
    )]
    pub(crate) lang: Lang,
    #[cfg(feature = "gui")]
    #[arg(skip)]
    pub(crate) gui_language: Option<Lang>,
    /// Suppress human-readable parser diagnostics, but keep JSON and exit codes.
    #[arg(long, global = true)]
    quiet: bool,
    /// Mermaid files to open as GUI tabs.
    files: Vec<PathBuf>,
    #[command(subcommand)]
    command: Option<Action>,
}

/// Subcommands and their arguments as specified by the CLI contract.
#[derive(Subcommand)]
enum Action {
    /// Parse Mermaid source and report diagnostics.
    Check {
        /// Mermaid file, or '-' for standard input.
        file: PathBuf,
    },
    /// Print the schema-1 JSON model or errors.
    Parse {
        /// Mermaid file, or '-' for standard input.
        file: PathBuf,
        /// Indent the JSON output.
        #[arg(long)]
        pretty: bool,
    },
    /// Export a diagram. Use -o - to write SVG to standard output.
    Render {
        /// Mermaid file, or '-' for standard input.
        file: PathBuf,
        /// Output file. The extension selects the format.
        #[arg(short, long, value_name = "OUT")]
        output: PathBuf,
        /// Export scale.
        #[arg(long, value_name = "N")]
        scale: Option<f64>,
    },
    /// Print the element list as JSON.
    Layout {
        /// Mermaid file, or '-' for standard input.
        file: PathBuf,
        /// Add layout directives to the document.
        #[arg(long)]
        write: bool,
    },
}

/// Failures other than a successfully reported set of parser diagnostics.
pub(crate) enum Failure<'a> {
    OutputExtension,
    ExportScale,
    CannotWriteStdin,
    /// GUI file arguments were combined with a subcommand.
    FilesWithCommand,
    #[cfg(feature = "gui")]
    Gui(String),
    /// Opening or reading the input failed.
    ReadInput {
        file: &'a std::path::Path,
        source: io::Error,
    },
    /// Writing a human-readable message or finishing JSON output failed.
    WriteOutput(io::Error),
    /// Serializing or streaming JSON failed.
    JsonOutput(serde_json::Error),
}

impl Failure<'_> {
    /// Exit code for the failure, independent of localization.
    #[must_use]
    pub(crate) fn exit_code(&self) -> ExitCode {
        match self {
            Self::OutputExtension
            | Self::ExportScale
            | Self::CannotWriteStdin
            | Self::FilesWithCommand => ExitCode::from(2),
            #[cfg(feature = "gui")]
            Self::Gui(_) => ExitCode::from(3),
            Self::ReadInput { .. } | Self::WriteOutput(_) | Self::JsonOutput(_) => {
                ExitCode::from(3)
            }
        }
    }
}

/// Result of a command whose input and output were handled successfully.
pub(crate) enum Outcome {
    /// No diagnostics.
    Ok,
    /// One or more parse diagnostics.
    Diagnostics,
}

impl Outcome {
    /// Exit code for this outcome.
    #[must_use]
    pub(crate) fn exit_code(self) -> ExitCode {
        match self {
            Self::Ok => ExitCode::SUCCESS,
            Self::Diagnostics => ExitCode::from(1),
        }
    }
}

impl Cli {
    /// Execute a command, or open the desktop application without a subcommand.
    pub(crate) fn run(&self) -> Result<Outcome, Failure<'_>> {
        if self.command.is_some() && !self.files.is_empty() {
            return Err(Failure::FilesWithCommand);
        }
        match &self.command {
            Some(Action::Check { file }) => check::run(file, self.lang, self.quiet),
            Some(Action::Parse { file, pretty }) => {
                parse::run(file, self.lang, self.quiet, *pretty)
            }
            Some(Action::Render {
                file,
                output,
                scale,
            }) => draw::render(file, output, scale.unwrap_or(1.0), self.lang, self.quiet),
            Some(Action::Layout { file, write }) => {
                draw::layout(file, *write, self.lang, self.quiet)
            }
            None => {
                #[cfg(not(feature = "gui"))]
                Self::command().print_help().map_err(Failure::WriteOutput)?;
                #[cfg(feature = "gui")]
                crate::app::run(&self.files, self.gui_language).map_err(Failure::Gui)?;
                Ok(Outcome::Ok)
            }
        }
    }
}

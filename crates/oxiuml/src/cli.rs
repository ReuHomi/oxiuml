//! Command-line arguments and subcommand dispatch.

use std::{io, path::PathBuf, process::ExitCode};

use clap::{CommandFactory, Parser, Subcommand};

use crate::{
    commands::{check, parse},
    i18n::Lang,
};

/// Command line for the UML application. GUI startup is not wired up yet.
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
    /// Suppress human-readable parser diagnostics, but keep JSON and exit codes.
    #[arg(long, global = true)]
    quiet: bool,
    /// Files to open in the GUI (not available yet).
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
    /// Export a diagram (not implemented yet).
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
    /// Print the element list (not implemented yet).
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
    /// The selected command is reserved for a future release.
    NotImplemented(&'static str),
    /// GUI file arguments were combined with a subcommand.
    FilesWithCommand,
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
            Self::NotImplemented(_) | Self::FilesWithCommand => ExitCode::from(2),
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
    /// Execute a command, or print help while GUI startup is unavailable.
    pub(crate) fn run(&self) -> Result<Outcome, Failure<'_>> {
        if self.command.is_some() && !self.files.is_empty() {
            return Err(Failure::FilesWithCommand);
        }
        match &self.command {
            Some(Action::Check { file }) => check::run(file, self.lang, self.quiet),
            Some(Action::Parse { file, pretty }) => {
                parse::run(file, self.lang, self.quiet, *pretty)
            }
            Some(Action::Render { .. }) => Err(Failure::NotImplemented("render")),
            Some(Action::Layout { .. }) => Err(Failure::NotImplemented("layout")),
            None => {
                Self::command().print_help().map_err(Failure::WriteOutput)?;
                Ok(Outcome::Ok)
            }
        }
    }
}

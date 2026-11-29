//! Application languages and message catalogue.

mod messages;

use std::{fmt, str::FromStr};

pub(crate) use messages::{Msg, ParserDetail};

/// Language for human-readable output. Machine-readable output does not use it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum Lang {
    /// English.
    #[default]
    En,
    /// Korean.
    Ko,
}

/// The supplied language code is not supported.
#[derive(Debug)]
pub(crate) struct InvalidLang;

impl fmt::Display for InvalidLang {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("expected 'en' or 'ko'")
    }
}

impl std::error::Error for InvalidLang {}

impl FromStr for Lang {
    type Err = InvalidLang;

    fn from_str(code: &str) -> Result<Self, Self::Err> {
        match code {
            "en" => Ok(Self::En),
            "ko" => Ok(Self::Ko),
            _ => Err(InvalidLang),
        }
    }
}

#[cfg(test)]
mod tests;

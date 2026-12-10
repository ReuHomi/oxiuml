use std::{
    fs::{self, File},
    io,
    path::Path,
};

pub(super) use crate::storage::{MAX_BYTES, normalize, replace};
use crate::storage::{digest, prepare_replacement, prepare_source, read_bytes, read_normalized};

/// Raw bytes fingerprint for the path associated with a document.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct DiskSnapshot(u64);

#[derive(Debug)]
pub(super) enum SaveError {
    Io(io::Error),
    ModifiedExternally,
    OpenInAnotherTab,
}

impl From<io::Error> for SaveError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

#[derive(Clone, Copy)]
pub(super) enum SaveMode {
    Check,
    Overwrite,
}

pub(super) fn is_mmd(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("mmd"))
}

fn open_regular_file(path: &Path) -> io::Result<File> {
    if !fs::metadata(path)?.is_file() {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }
    File::open(path)
}

pub(super) fn read(path: &Path) -> io::Result<(String, DiskSnapshot)> {
    let source = read_normalized(open_regular_file(path)?, MAX_BYTES)?;
    Ok((source.text, DiskSnapshot(source.digest)))
}

fn snapshot(path: &Path) -> io::Result<DiskSnapshot> {
    let bytes = read_bytes(open_regular_file(path)?, MAX_BYTES)?;
    Ok(DiskSnapshot(digest(&bytes)))
}

pub(super) fn save(
    path: &Path,
    code: &str,
    expected: Option<&DiskSnapshot>,
) -> Result<DiskSnapshot, SaveError> {
    let code = prepare_source(code)?;
    let replacement = prepare_replacement(path, code.as_bytes())?;
    let saved = DiskSnapshot(digest(code.as_bytes()));
    if let Some(expected) = expected {
        match snapshot(path) {
            Ok(current) if current == *expected => {}
            Ok(_) => return Err(SaveError::ModifiedExternally),
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::NotFound
                        | io::ErrorKind::FileTooLarge
                        | io::ErrorKind::InvalidInput
                ) =>
            {
                return Err(SaveError::ModifiedExternally);
            }
            Err(error) => return Err(error.into()),
        }
    }
    // This check and replacement are not atomic together. Other processes can still race.
    replacement.persist(path).map_err(|error| error.error)?;
    Ok(saved)
}

// Use the same path identity for opening and saving. Hard-link aliases are not detected.
pub(super) fn same_file(a: &Path, b: &Path) -> bool {
    a == b
        || fs::canonicalize(a)
            .ok()
            .zip(fs::canonicalize(b).ok())
            .is_some_and(|(a, b)| a == b)
        || File::open(a)
            .and_then(|file| identity(&file))
            .ok()
            .zip(File::open(b).and_then(|file| identity(&file)).ok())
            .is_some_and(|(a, b)| a == b)
}

pub(super) fn existing(path: &Path) -> io::Result<std::path::PathBuf> {
    // `absolute` does not insert Windows' verbatim prefix into the tab title or dialogs.
    if !fs::metadata(path)?.is_file() {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }
    std::path::absolute(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_and_atomically_replaces_mmd() -> Result<(), SaveError> {
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("한글.MMD");
        assert!(is_mmd(&path));
        fs::write(&path, "\u{feff}classDiagram\r\nclass A\r")?;
        assert_eq!(read(&path)?.0, "classDiagram\nclass A\n");
        save(&path, "\u{feff}classDiagram\r\nclass B\r", None)?;
        assert_eq!(fs::read_to_string(&path)?, "classDiagram\nclass B\n");
        assert!(save(&path, &"x".repeat(MAX_BYTES + 1), None).is_err());
        assert_eq!(read(&path)?.0, "classDiagram\nclass B\n");
        fs::write(&path, vec![b'a'; MAX_BYTES + 1])?;
        assert!(read(&path).is_err());
        Ok(())
    }
}

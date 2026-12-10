use std::{
    io::{self, Read, Write},
    path::Path,
};

pub(crate) const MAX_BYTES: usize = 5 * 1024 * 1024;

pub(crate) fn normalize(code: &str) -> String {
    code.strip_prefix('\u{feff}')
        .unwrap_or(code)
        .replace("\r\n", "\n")
        .replace('\r', "\n")
}

pub(crate) fn read_bytes(reader: impl Read, limit: usize) -> io::Result<Vec<u8>> {
    let mut data = Vec::new();
    reader
        .take((limit as u64).saturating_add(1))
        .read_to_end(&mut data)?;
    if data.len() > limit {
        return Err(io::Error::from(io::ErrorKind::FileTooLarge));
    }
    Ok(data)
}

pub(crate) struct NormalizedSource {
    pub text: String,
    #[cfg(feature = "gui")]
    pub digest: u64,
}

// A process-local fingerprint for detecting accidental edits, not authentication.
#[cfg(feature = "gui")]
pub(crate) fn digest(bytes: &[u8]) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};

    let mut hash = DefaultHasher::new();
    bytes.hash(&mut hash);
    hash.finish()
}

pub(crate) fn read_normalized(reader: impl Read, limit: usize) -> io::Result<NormalizedSource> {
    let data = read_bytes(reader, limit)?;
    let text = String::from_utf8(data)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    Ok(NormalizedSource {
        #[cfg(feature = "gui")]
        digest: digest(text.as_bytes()),
        text: normalize(&text),
    })
}

pub(crate) fn prepare_source(code: &str) -> io::Result<String> {
    let code = normalize(code);
    if code.len() > MAX_BYTES {
        return Err(io::Error::from(io::ErrorKind::FileTooLarge));
    }
    Ok(code)
}

pub(crate) fn save_source(path: &Path, code: &str) -> io::Result<()> {
    replace(path, prepare_source(code)?.as_bytes())
}

pub(crate) fn temporary(path: &Path) -> io::Result<tempfile::NamedTempFile> {
    let directory = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    tempfile::NamedTempFile::new_in(directory)
}

pub(crate) fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    prepare_replacement(path, bytes)?
        .persist(path)
        .map_err(|error| error.error)?;
    Ok(())
}

pub(crate) fn prepare_replacement(
    path: &Path,
    bytes: &[u8],
) -> io::Result<tempfile::NamedTempFile> {
    let mut file = temporary(path)?;
    // On Unix a replacement keeps the existing file's permission bits.
    #[cfg(unix)]
    if let Ok(meta) = std::fs::metadata(path) {
        file.as_file().set_permissions(meta.permissions())?;
    }
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    Ok(file)
}

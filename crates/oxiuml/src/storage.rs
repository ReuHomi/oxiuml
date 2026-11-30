use std::{
    io::{self, Write},
    path::Path,
};

pub(crate) const MAX_BYTES: usize = 5 * 1024 * 1024;

pub(crate) fn normalize(code: &str) -> String {
    code.strip_prefix('\u{feff}')
        .unwrap_or(code)
        .replace("\r\n", "\n")
        .replace('\r', "\n")
}

pub(crate) fn save_source(path: &Path, code: &str) -> io::Result<()> {
    let code = normalize(code);
    if code.len() > MAX_BYTES {
        return Err(io::Error::from(io::ErrorKind::FileTooLarge));
    }
    replace(path, code.as_bytes())
}

pub(crate) fn temporary(path: &Path) -> io::Result<tempfile::NamedTempFile> {
    let directory = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    tempfile::NamedTempFile::new_in(directory)
}

pub(crate) fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = temporary(path)?;
    // On Unix a replacement keeps the existing file's permission bits.
    #[cfg(unix)]
    if let Ok(meta) = std::fs::metadata(path) {
        file.as_file().set_permissions(meta.permissions())?;
    }
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(path).map_err(|error| error.error)?;
    Ok(())
}

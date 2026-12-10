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

pub(crate) fn decode_normalized(data: Vec<u8>) -> io::Result<String> {
    let text =
        String::from_utf8(data).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    Ok(normalize(&text))
}

pub(crate) fn read_normalized(reader: impl Read, limit: usize) -> io::Result<String> {
    decode_normalized(read_bytes(reader, limit)?)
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

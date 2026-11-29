use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::Path,
};

pub(super) const MAX_BYTES: usize = 5 * 1024 * 1024;

pub(super) fn is_mmd(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("mmd"))
}

pub(super) fn normalize(code: &str) -> String {
    code.strip_prefix('\u{feff}')
        .unwrap_or(code)
        .replace("\r\n", "\n")
        .replace('\r', "\n")
}

pub(super) fn read(path: &Path) -> io::Result<String> {
    let mut data = Vec::new();
    File::open(path)?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut data)?;
    if data.len() > MAX_BYTES {
        return Err(io::Error::from(io::ErrorKind::FileTooLarge));
    }
    let data =
        String::from_utf8(data).map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    Ok(normalize(&data))
}

pub(super) fn save(path: &Path, code: &str) -> io::Result<()> {
    let code = normalize(code);
    if code.len() > MAX_BYTES {
        return Err(io::Error::from(io::ErrorKind::FileTooLarge));
    }
    replace(path, code.as_bytes())
}

pub(super) fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let directory = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(directory)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(path).map_err(|error| error.error)?;
    Ok(())
}

pub(super) fn existing(path: &Path) -> io::Result<std::path::PathBuf> {
    // `absolute` does not insert Windows' verbatim prefix into the tab title or dialogs.
    fs::metadata(path)?;
    std::path::absolute(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_and_atomically_replaces_mmd() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("한글.MMD");
        assert!(is_mmd(&path));
        fs::write(&path, "\u{feff}classDiagram\r\nclass A\r")?;
        assert_eq!(read(&path)?, "classDiagram\nclass A\n");
        save(&path, "\u{feff}classDiagram\r\nclass B\r")?;
        assert_eq!(fs::read_to_string(&path)?, "classDiagram\nclass B\n");
        assert!(save(&path, &"x".repeat(MAX_BYTES + 1)).is_err());
        assert_eq!(read(&path)?, "classDiagram\nclass B\n");
        fs::write(&path, vec![b'a'; MAX_BYTES + 1])?;
        assert!(read(&path).is_err());
        Ok(())
    }
}

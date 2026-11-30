use std::{
    fs::{self, File},
    io::{self, Read},
    path::Path,
};

pub(super) use crate::storage::{MAX_BYTES, normalize, replace, save_source as save};

pub(super) fn is_mmd(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("mmd"))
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

pub(super) fn same_file(a: &Path, b: &Path) -> bool {
    a == b
        || fs::canonicalize(a)
            .ok()
            .zip(fs::canonicalize(b).ok())
            .is_some_and(|(a, b)| a == b)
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

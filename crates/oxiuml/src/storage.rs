use std::{
    io::{self, Read, Write},
    path::{Path, PathBuf},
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

// A fingerprint for detecting accidental edits, not authentication. Another build can give
// a different value. For recovered text, that causes only an unnecessary conflict prompt.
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

/// Resolve a symbolic link so that a replacement changes its target, not the link.
/// A link without a target is replaced.
pub(crate) fn destination(path: &Path) -> PathBuf {
    std::fs::symlink_metadata(path)
        .ok()
        .filter(std::fs::Metadata::is_symlink)
        .and_then(|_| std::fs::canonicalize(path).ok())
        .unwrap_or_else(|| path.to_owned())
}

/// Create a temporary file beside a resolved destination.
pub(crate) fn temporary(destination: &Path) -> io::Result<tempfile::NamedTempFile> {
    let directory = destination
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    #[cfg(not(unix))]
    let builder = tempfile::Builder::new();
    // A new document has the usual permission bits, restricted by the umask.
    #[cfg(unix)]
    let builder = {
        use std::os::unix::fs::PermissionsExt;
        let mut builder = tempfile::Builder::new();
        builder.permissions(std::fs::Permissions::from_mode(0o666));
        builder
    };
    builder.tempfile_in(directory)
}

/// On Unix a replacement keeps the existing file's permission bits.
#[cfg(unix)]
pub(crate) fn keep_permissions(temporary: &Path, destination: &Path) -> io::Result<()> {
    if let Ok(meta) = std::fs::metadata(destination) {
        std::fs::set_permissions(temporary, meta.permissions())?;
    }
    Ok(())
}

pub(crate) fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let destination = destination(path);
    prepare_replacement(&destination, bytes)?
        .persist(&destination)
        .map_err(|error| error.error)?;
    Ok(())
}

pub(crate) fn prepare_replacement(
    destination: &Path,
    bytes: &[u8],
) -> io::Result<tempfile::NamedTempFile> {
    let mut file = temporary(destination)?;
    #[cfg(unix)]
    keep_permissions(file.path(), destination)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    Ok(file)
}

#[cfg(all(test, unix))]
mod tests {
    use std::{
        fs,
        os::unix::fs::{PermissionsExt, symlink},
    };

    use super::*;

    fn mode(path: &Path) -> io::Result<u32> {
        Ok(fs::metadata(path)?.permissions().mode() & 0o777)
    }

    #[test]
    fn ox19_replacement_writes_through_a_symbolic_link() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let target = dir.path().join("shared").join("diagram.mmd");
        let link = dir.path().join("link.mmd");
        fs::create_dir(dir.path().join("shared"))?;
        fs::write(&target, "old")?;
        symlink(&target, &link)?;
        save_source(&link, "new")?;
        assert!(fs::symlink_metadata(&link)?.is_symlink());
        assert_eq!(fs::read_to_string(&target)?, "new");
        Ok(())
    }

    #[test]
    fn ox20_new_files_use_the_default_mode_and_old_files_keep_theirs() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let plain = dir.path().join("plain");
        fs::write(&plain, "")?;
        let new = dir.path().join("new.mmd");
        save_source(&new, "a")?;
        assert_eq!(mode(&new)?, mode(&plain)?);
        fs::set_permissions(&new, fs::Permissions::from_mode(0o640))?;
        save_source(&new, "b")?;
        assert_eq!(mode(&new)?, 0o640);
        Ok(())
    }
}

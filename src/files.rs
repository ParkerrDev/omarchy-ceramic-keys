//! Open without waiting on pipes, verify the descriptor, then bound actual reads.
use std::fs::OpenOptions;
use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

pub(super) const TEXT_LIMIT: usize = 64 * 1024;

pub(super) fn read(path: &Path, limit: usize) -> io::Result<Vec<u8>> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY)
        .open(path)?;
    let meta = file.metadata()?;
    let max = u64::try_from(limit).map_err(io::Error::other)?;
    if !meta.is_file() || meta.len() > max {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            "expected a regular file within the size limit",
        ));
    }
    let mut bytes = Vec::new();
    let size = usize::try_from(meta.len()).map_err(io::Error::other)?;
    bytes.try_reserve_exact(size.saturating_add(1)).map_err(io::Error::other)?;
    file.take(max.saturating_add(1)).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(io::Error::new(ErrorKind::InvalidData, "file grew beyond size limit"));
    }
    Ok(bytes)
}

pub(super) fn text(path: &Path) -> io::Result<String> {
    String::from_utf8(read(path, TEXT_LIMIT)?).map_err(|error| io::Error::new(ErrorKind::InvalidData, error))
}

/// Publish status without writing through a pre-existing link or pipe.
pub(super) fn publish(path: &Path, text: &str) -> io::Result<()> {
    let folder = path.parent().ok_or_else(|| io::Error::other("no runtime folder"))?;
    if text.len() > TEXT_LIMIT {
        return Err(io::Error::new(ErrorKind::InvalidData, "status too large"));
    }
    let mut staged = tempfile::NamedTempFile::new_in(folder)?;
    staged.write_all(text.as_bytes())?;
    staged.persist(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_text_and_rejects_special_files() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("config.toml");
        std::fs::write(&path, vec![b' '; TEXT_LIMIT])?;
        assert_eq!(text(&path)?.len(), TEXT_LIMIT);
        std::fs::write(&path, vec![b' '; TEXT_LIMIT.saturating_add(1)])?;
        assert!(text(&path).is_err());
        assert!(text(dir.path()).is_err());
        assert!(text(Path::new("/dev/null")).is_err());
        Ok(())
    }
}

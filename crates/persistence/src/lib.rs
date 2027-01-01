pub mod watch;
use howling_core::Map;
pub mod journal;
pub mod library;
pub mod settings;
pub fn write_new(
    path: &Path,
    write: impl FnOnce(&mut fs::File) -> io::Result<()>,
) -> io::Result<()> {
    let mut temp = tempfile::NamedTempFile::new_in(parent(path))?;
    write(temp.as_file_mut())?;
    temp.as_file().sync_all()?;
    temp.persist_noclobber(path).map_err(|e| e.error)?;
    Ok(())
}
use howling_formats::Source;
use std::{
    fs,
    io::{self, Write},
    path::Path,
};
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Format(#[from] howling_formats::Error),
    #[error("verification failed")]
    Mismatch,
    #[error("external modification")]
    External,
    #[error("concurrent changes preserved in {0}")]
    Race(std::path::PathBuf),
}
pub fn save_copy(path: &Path, source: &Source, map: &Map) -> Result<Source, Error> {
    let (temp, parsed) = prepare(path, source, map, |f, b| f.write_all(b))?;
    temp.persist_noclobber(path).map_err(|e| e.error)?;
    Ok(parsed)
}
pub fn create(path: &Path, map: &Map, format: howling_formats::Format) -> Result<Source, Error> {
    let bytes = howling_formats::serialize(map, format, "\n")?;
    let src = Source::read(bytes)?;
    if !src.map.equivalent(map) {
        return Err(Error::Mismatch);
    }
    save_copy(path, &src, map)
}
/// Last resort when both GPU and recovery storage have failed.
pub fn emergency_copy(root: &Path, map: &Map) -> Result<std::path::PathBuf, Error> {
    let dir = tempfile::Builder::new()
        .prefix("HowlingDMM-")
        .tempdir_in(root)?;
    let path = dir.path().join("Recovery.dmm");
    create(&path, map, howling_formats::Format::Dmm)?;
    let _ = dir.keep();
    Ok(path)
}
fn prepare(
    path: &Path,
    source: &Source,
    map: &Map,
    write: impl FnOnce(&mut fs::File, &[u8]) -> io::Result<()>,
) -> Result<(tempfile::NamedTempFile, Source), Error> {
    let mut temp = tempfile::Builder::new()
        .prefix(".howling-")
        .tempfile_in(parent(path))?;
    write(temp.as_file_mut(), &source.encode(map)?)?;
    temp.as_file().sync_all()?;
    let parsed = Source::read(fs::read(temp.path())?)?;
    if !parsed.map.equivalent(map) {
        return Err(Error::Mismatch);
    }
    Ok((temp, parsed))
}
fn parent(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}
pub fn replace(path: &Path, source: &Source, map: &Map) -> Result<Source, Error> {
    replace_checked(path, source, map, || Ok(()))
}
fn replace_checked(
    path: &Path,
    source: &Source,
    map: &Map,
    before_swap: impl FnOnce() -> io::Result<()>,
) -> Result<Source, Error> {
    let path = path.canonicalize()?;
    let dir = parent(&path).join(".howling-backups");
    fs::create_dir_all(&dir)?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(dir.join("save.lock"))?;
    lock.try_lock().map_err(io::Error::from)?;
    if fs::read(&path)? != source.raw.as_bytes() {
        return Err(Error::External);
    }
    let (temp, parsed) = prepare(&path, source, map, |f, b| f.write_all(b))?;
    let folder = tempfile::Builder::new()
        .prefix("previous-")
        .tempdir_in(&dir)?
        .keep();
    let previous = folder.join(path.file_name().ok_or(Error::Mismatch)?);
    if fs::read(&path)? != source.raw.as_bytes() {
        return Err(Error::External);
    }
    before_swap()?;
    swap(&path, temp, &previous)?;
    if fs::read(&previous).ok().as_deref() != Some(source.raw.as_bytes())
        || fs::read(&path).ok().as_deref() != Some(parsed.raw.as_bytes())
    {
        return Err(Error::Race(previous));
    }
    Ok(parsed)
}
#[cfg(windows)]
fn swap(path: &Path, temp: tempfile::NamedTempFile, previous: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    let target = wide(path);
    let temp = temp.into_temp_path();
    let replacement = wide(&temp);
    let backup = wide(previous);
    // SAFETY: all three UTF-16 paths are terminated and live for this call.
    let ok = unsafe {
        windows_sys::Win32::Storage::FileSystem::ReplaceFileW(
            target.as_ptr(),
            replacement.as_ptr(),
            backup.as_ptr(),
            0,
            std::ptr::null(),
            std::ptr::null(),
        )
    };
    if ok == 0 {
        let err = io::Error::last_os_error();
        if !path.exists() && previous.exists() {
            fs::hard_link(previous, path)?;
        }
        return Err(err);
    }
    Ok(())
}
#[cfg(not(windows))]
fn swap(path: &Path, temp: tempfile::NamedTempFile, previous: &Path) -> io::Result<()> {
    fs::hard_link(path, previous)?;
    temp.persist(path).map_err(|e| e.error)?;
    Ok(())
}
#[cfg(test)]
mod tests;

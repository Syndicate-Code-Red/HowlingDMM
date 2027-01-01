use super::*;
use std::path::PathBuf;
fn folder() -> io::Result<PathBuf> {
    Ok(crate::settings::home()?.join("rooms"))
}
fn validate(name: &str) -> io::Result<()> {
    let upper = name.to_ascii_uppercase();
    if matches!(upper.as_str(), "CON" | "PRN" | "NUL" | "AUX")
        || (upper.starts_with("COM") || upper.starts_with("LPT"))
            && upper.len() == 4
            && upper.as_bytes()[3].is_ascii_digit()
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    if name.is_empty()
        || name.len() > 160
        || !name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '_' | '-'))
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Ok(())
}
pub fn store(name: &str, map: &Map, png: &[u8]) -> Result<(), Error> {
    validate(name)?;
    let dir = folder()?;
    fs::create_dir_all(&dir)?;
    let file = dir.join(format!("{name}.dmm"));
    if file.with_extension("png").try_exists()? {
        return Err(io::Error::from(io::ErrorKind::AlreadyExists).into());
    }
    let mut preview = tempfile::NamedTempFile::new_in(&dir)?;
    preview.write_all(png)?;
    preview.as_file().sync_all()?;
    create(&file, map, howling_formats::Format::Tgm)?;
    preview
        .persist_noclobber(file.with_extension("png"))
        .map_err(|e| e.error)?;
    Ok(())
}
pub fn restore(name: &str) -> Result<Map, Error> {
    validate(name)?;
    let file = folder()?.join(format!("{name}.dmm"));
    Ok(Source::read(fs::read(file)?)?.map)
}
pub fn list() -> io::Result<Vec<(String, Vec<u8>)>> {
    let dir = folder()?;
    if !dir.exists() {
        return Ok(vec![]);
    }
    let mut names = vec![];
    for entry in dir.read_dir()? {
        let file = entry?.path();
        if file.extension().is_none_or(|s| s != "dmm") {
            continue;
        }
        let Some(name) = file.file_stem().and_then(|n| n.to_str()) else {
            continue;
        };
        if validate(name).is_err() {
            continue;
        }
        let icon = file.with_extension("png");
        let bytes = if icon.metadata().is_ok_and(|m| m.len() < 512 * 1024) {
            fs::read(icon).unwrap_or_default()
        } else {
            vec![]
        };
        names.push((name.to_owned(), bytes))
    }
    names.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(names)
}
pub fn import(path: &Path) -> Result<Map, Error> {
    Ok(Source::read(fs::read(path)?)?.map)
}
pub fn import_name(path: &Path) -> String {
    let name: String = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .chars()
        .take(32)
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, ' ' | '_' | '-') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let name = name.trim();
    let base = if validate(name).is_err() {
        "Prefab"
    } else {
        name
    };
    let Ok(dir) = folder() else {
        return base.into();
    };
    let mut result = base.to_string();
    for n in 2..10000 {
        if !dir.join(format!("{result}.dmm")).exists()
            && !dir.join(format!("{result}.png")).exists()
        {
            break;
        }
        result = format!("{base} {n}");
    }
    result
}
pub fn export(name: &str, path: &Path) -> Result<(), Error> {
    validate(name)?;
    let source = Source::read(fs::read(folder()?.join(format!("{name}.dmm")))?)?;
    save_copy(path, &source, &source.map)?;
    Ok(())
}

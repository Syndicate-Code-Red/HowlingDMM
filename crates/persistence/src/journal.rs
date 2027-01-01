//! Each session owns a separate log. A durable checkpoint precedes every run
//! of patches. A broken final frame never invalidates earlier transactions.
use super::*;
use howling_core::{Pos, Stack};
use howling_formats::{Format, serialize};
use sha2::{Digest, Sha256};
use std::{io::Read, path::PathBuf};
const MAGIC: &[u8; 8] = b"HDMMLOG2";
const MAX: usize = 256 << 20;
pub struct Journal {
    root: PathBuf,
    session: String,
    log: Option<fs::File>,
    count: u64,
    previous: Option<Map>,
}
/// An acknowledgement belongs to a single immutable prefix of a session.
/// Later appends receive a different receipt, even in a concurrent editor.
#[derive(Clone)]
pub struct Receipt(PathBuf);
impl Receipt {
    pub fn acknowledge(&self) -> io::Result<()> {
        match write_new(&self.0, |f| f.write_all(b"HDMMSAVED1")) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && self.confirmed() => Ok(()),
            result => result,
        }
    }
    fn confirmed(&self) -> bool {
        fs::read(&self.0).is_ok_and(|bytes| bytes == b"HDMMSAVED1")
    }
}
pub struct Recovery {
    pub receipt: Receipt,
    pub file: PathBuf,
    pub modified: Option<std::time::SystemTime>,
    pub map: Map,
    pub revision: u64,
    pub torn: bool,
    pub conflict: bool,
}
pub fn directory(base: &Path, path: &Path) -> io::Result<PathBuf> {
    let absolute = path.canonicalize()?;
    let key = Sha256::digest(absolute.as_os_str().as_encoded_bytes());
    Ok(base.join(format!("{key:x}")))
}
pub fn discover_for(base: &Path, path: &Path, source: &Source) -> io::Result<Vec<Recovery>> {
    let mut list = discover(&directory(base, path)?, source)?;
    if list.len() < 5 {
        let absolute = path.canonicalize()?;
        let legacy = base.join(format!(
            "{:08x}",
            crc32fast::hash(absolute.as_os_str().as_encoded_bytes())
        ));
        list.extend(discover(&legacy, source)?.into_iter().take(5 - list.len()));
    }
    Ok(list)
}
fn record(file: &mut fs::File, rev: u64, bytes: &[u8]) -> io::Result<()> {
    if bytes.len() > MAX {
        return Err(io::ErrorKind::FileTooLarge.into());
    }
    let mut hash = crc32fast::Hasher::new();
    hash.update(&rev.to_le_bytes());
    hash.update(bytes);
    file.write_all(&(bytes.len() as u32).to_le_bytes())?;
    file.write_all(&rev.to_le_bytes())?;
    file.write_all(&hash.finalize().to_le_bytes())?;
    file.write_all(bytes)?;
    file.sync_all()
}
fn take(file: &mut fs::File) -> io::Result<(u64, Vec<u8>)> {
    let mut header = [0; 16];
    file.read_exact(&mut header)?;
    let len = u32::from_le_bytes(header[..4].try_into().unwrap()) as usize;
    if len > MAX {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut bytes = vec![0; len];
    file.read_exact(&mut bytes)?;
    let mut hash = crc32fast::Hasher::new();
    hash.update(&header[4..12]);
    hash.update(&bytes);
    if hash.finalize().to_le_bytes() != header[12..] {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok((u64::from_le_bytes(header[4..12].try_into().unwrap()), bytes))
}
fn versions(dir: &Path) -> io::Result<Vec<PathBuf>> {
    if !dir.try_exists()? {
        return Ok(vec![]);
    }
    let mut v = dir
        .read_dir()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|s| s == "hdj"))
        .collect::<Vec<_>>();
    v.sort();
    v.reverse();
    Ok(v)
}
impl Journal {
    pub fn new(root: PathBuf) -> Self {
        let session = format!(
            "{:032}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos(),
            std::process::id()
        );
        Self {
            root,
            session,
            log: None,
            count: 0,
            previous: None,
        }
    }
    pub fn write(&mut self, source: &Source, map: &Map, rev: u64) -> Result<(), Error> {
        if self.log.is_none()
            || self.count.is_multiple_of(32)
            || self
                .previous
                .as_ref()
                .is_none_or(|m| m.size() != map.size())
        {
            fs::create_dir_all(&self.root)?;
            let bytes = serialize(map, Format::Dmm, "\n")?;
            let mut temp = tempfile::NamedTempFile::new_in(&self.root)?;
            temp.write_all(MAGIC)?;
            temp.write_all(&Sha256::digest(source.raw.as_bytes()))?;
            record(temp.as_file_mut(), rev, &bytes)?;
            let path = self.root.join(format!("{}-{rev:020}.hdj", self.session));
            let mut log = temp.persist_noclobber(&path).map_err(|e| e.error)?;
            let check = read(&path, source)?;
            if !check.map.equivalent(map) {
                return Err(Error::Mismatch);
            }
            io::Seek::seek(&mut log, io::SeekFrom::End(0))?;
            self.log = Some(log);
            for old in versions(&self.root)?.into_iter().skip(5) {
                if old != path
                    && old
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .starts_with(&self.session)
                {
                    fs::remove_file(old)?;
                }
            }
        } else if let (Some(file), Some(previous)) = (&mut self.log, &self.previous) {
            let changes = previous.differences(map);
            let bytes = patch(&changes)?;
            if let Err(e) = record(file, rev, &bytes) {
                self.log = None;
                return Err(e.into());
            }
        }
        self.previous = Some(map.clone());
        self.count += 1;
        Ok(())
    }
    pub fn clean(&mut self) -> io::Result<()> {
        self.log = None;
        self.previous = None;
        for path in versions(&self.root)? {
            if path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .starts_with(&self.session)
            {
                fs::remove_file(path)?;
            }
        }
        Ok(())
    }
}
fn patch(changes: &[(Pos, Stack)]) -> Result<Vec<u8>, Error> {
    let mut bytes = vec![];
    bytes.extend_from_slice(&(changes.len() as u32).to_le_bytes());
    if changes.is_empty() {
        return Ok(bytes);
    }
    let mut line = Map::new(Pos::new(changes.len() as u32, 1, 1), changes[0].1.clone())
        .map_err(howling_formats::Error::from)?;
    for (i, (p, stack)) in changes.iter().enumerate() {
        for n in [p.x, p.y, p.z] {
            bytes.extend_from_slice(&n.to_le_bytes());
        }
        line.set(Pos::new(i as u32 + 1, 1, 1), stack.clone())
            .map_err(howling_formats::Error::from)?;
    }
    bytes.extend_from_slice(&serialize(&line, Format::Dmm, "\n")?);
    Ok(bytes)
}
fn apply(map: &Map, bytes: &[u8]) -> Option<Map> {
    let mut cur = io::Cursor::new(bytes);
    let mut next = || {
        let mut b = [0; 4];
        cur.read_exact(&mut b).ok()?;
        Some(u32::from_le_bytes(b))
    };
    let n = next()?;
    if n == 0 {
        return Some(map.clone());
    }
    let body = bytes.get(4 + 12 * n as usize..)?;
    let line = Source::read(body.to_vec()).ok()?.map;
    if line.size() != Pos::new(n, 1, 1) {
        return None;
    }
    let mut result = map.clone();
    for x in 1..=n {
        let pos = Pos::new(next()?, next()?, next()?);
        result.set(pos, line.get(Pos::new(x, 1, 1))?.clone()).ok()?;
    }
    Some(result)
}
pub fn read(path: &Path, source: &Source) -> Result<Recovery, Error> {
    let mut file = fs::File::open(path)?;
    let mut magic = [0; 8];
    file.read_exact(&mut magic)?;
    let conflict = if &magic == MAGIC {
        let mut digest = [0; 32];
        file.read_exact(&mut digest)?;
        digest != Sha256::digest(source.raw.as_bytes())[..]
    } else if &magic == b"HDMMLOG1" {
        let mut digest = [0; 4];
        file.read_exact(&mut digest)?;
        digest != crc32fast::hash(source.raw.as_bytes()).to_le_bytes()
    } else {
        return Err(Error::Mismatch);
    };
    let (mut revision, bytes) = take(&mut file)?;
    let mut map = Source::read(bytes)?.map;
    let end = file.metadata()?.len();
    let mut torn = false;
    while io::Seek::stream_position(&mut file)? < end {
        let Ok((rev, data)) = take(&mut file) else {
            torn = true;
            break;
        };
        if rev <= revision {
            torn = true;
            break;
        }
        let Some(next) = apply(&map, &data) else {
            torn = true;
            break;
        };
        revision = rev;
        map = next;
    }
    Ok(Recovery {
        receipt: Receipt(path.with_extension(format!("hdj.{revision}.{end}.saved"))),
        file: path.into(),
        modified: file.metadata()?.modified().ok(),
        map,
        revision,
        torn,
        conflict,
    })
}
pub fn discover(dir: &Path, source: &Source) -> io::Result<Vec<Recovery>> {
    Ok(versions(dir)?
        .into_iter()
        .filter_map(|p| read(&p, source).ok())
        .filter(|r| !r.receipt.confirmed() && !r.map.equivalent(&source.map))
        .take(5)
        .collect())
}

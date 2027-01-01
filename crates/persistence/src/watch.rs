use super::*;
use std::time::{Duration, Instant, SystemTime};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum State {
    #[default]
    Current,
    Modified,
    Unavailable,
}

#[derive(Clone, Copy, Default)]
pub struct Watch {
    pub state: State,
    stamp: Option<SystemTime>,
    checked: Option<Instant>,
}

impl Watch {
    pub fn poll(mut self, path: &Path, source: &Source) -> Self {
        let stamp = fs::metadata(path).and_then(|m| m.modified()).ok();
        if self.stamp != stamp
            || self
                .checked
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(30))
            || self.state == State::Unavailable
        {
            self.state = match fs::read(path) {
                Ok(bytes) if bytes == source.raw.as_bytes() => State::Current,
                Ok(_) => State::Modified,
                Err(_) => State::Unavailable,
            };
            self.checked = Some(Instant::now());
            self.stamp = stamp;
        }
        self
    }
}
#[test]
fn detects_disk_change_and_restore() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.dmm");
    let source = Source::read(b"\"a\" = (/turf,/area)\n(1,1,1) = {\"\na\n\"}\n".to_vec()).unwrap();
    let mut watch = Watch::default().poll(&path, &source);
    assert!(watch.state == State::Unavailable);
    fs::write(&path, "external").unwrap();
    watch = watch.poll(&path, &source);
    assert!(watch.state == State::Modified);
    fs::write(&path, source.raw.as_bytes()).unwrap();
    watch.checked = None;
    assert!(watch.poll(&path, &source).state == State::Current);
}

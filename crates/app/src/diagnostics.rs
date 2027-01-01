use super::*;
use howling_localization::Key::*;
pub type Failure = Box<dyn std::error::Error + Send + Sync>;

pub fn describe(lang: Lang, e: &(dyn std::error::Error + 'static)) -> String {
    use howling_formats::Error as Format;
    use howling_persistence::Error as Save;
    use std::io::ErrorKind;
    let pos = |k, p: &Pos| lang.format(k, format!("({}, {}, {})", p.x, p.y, p.z));
    let key = if let Some(e) = e.downcast_ref::<Fault>() {
        match e {
            Fault::Bounds(p) => return pos(Bounds, p),
            Fault::Size(p) => return pos(Size, p),
            Fault::Locked(p) => return pos(Locked, p),
            Fault::Stale => Stale,
        }
    } else if let Some(e) = e.downcast_ref::<Format>() {
        match e {
            Format::Syntax(n) => return lang.format(Syntax, n),
            Format::Encoding(n) => return lang.format(Encoding, n),
            Format::Exhausted => Exhausted,
            Format::Unmapped(p) => return pos(Unmapped, p),
            Format::Layout => Layout,
            Format::Model(e) => return describe(lang, e),
        }
    } else if let Some(e) = e.downcast_ref::<Save>() {
        match e {
            Save::Format(e) => return describe(lang, e),
            Save::Io(e) => return describe(lang, e),
            Save::Mismatch => Mismatch,
            Save::External => External,
            Save::Race(p) => return lang.format(Race, p.display()),
        }
    } else if let Some(e) = e.downcast_ref::<std::io::Error>() {
        match e.kind() {
            _ if matches!(e.raw_os_error(), Some(32 | 33)) => LockedFile,
            ErrorKind::PermissionDenied => Denied,
            ErrorKind::AlreadyExists => Exists,
            ErrorKind::StorageFull => Full,
            ErrorKind::NotFound => Missing,
            ErrorKind::InvalidInput | ErrorKind::IsADirectory | ErrorKind::NotADirectory => {
                BadInput
            }
            ErrorKind::InvalidData | ErrorKind::UnexpectedEof => BadData,
            ErrorKind::OutOfMemory => Memory,
            ErrorKind::FileTooLarge => LargeFile,
            ErrorKind::ReadOnlyFilesystem => ReadOnly,
            ErrorKind::Interrupted => Cancelled,
            _ => {
                if let Some(code) = e.raw_os_error() {
                    return lang.format(IoCode, code);
                } else {
                    Io
                }
            }
        }
    } else {
        return e.to_string();
    };
    lang.message(key).into()
}
#[test]
fn nested_errors_are_localized() {
    for (kind, key) in [
        (std::io::ErrorKind::StorageFull, Full),
        (std::io::ErrorKind::InvalidData, BadData),
        (std::io::ErrorKind::AlreadyExists, Exists),
    ] {
        let error = howling_persistence::Error::Io(kind.into());
        for lang in Lang::ALL {
            assert_eq!(describe(lang, &error), lang.message(key));
        }
    }
}

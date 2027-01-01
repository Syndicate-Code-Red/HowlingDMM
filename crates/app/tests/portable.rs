//! Validate the actual binary from the portable ZIP with no development tools on PATH.
#![cfg(windows)]
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::Path,
    process::Command,
    time::{Duration, Instant},
};
#[test]
#[ignore = "build the portable ZIP first, requires Windows desktop and GPU"]
fn extracted_archive() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dist");
    let root = if std::env::var_os("HOWLING_VERSIONED").is_some() {
        root.join(env!("CARGO_PKG_VERSION"))
    } else {
        root
    };
    let name = format!(
        "HowlingDMM-{}-windows-x64-portable.zip",
        env!("CARGO_PKG_VERSION")
    );
    let zip = root.join(&name);
    let temp = tempfile::Builder::new()
        .prefix("Проверка редактора ")
        .tempdir()
        .unwrap();
    let dir = temp.path();
    let package = dir.join("Папка маппера");
    let mut archive = zip::ZipArchive::new(fs::File::open(&zip).unwrap()).unwrap();
    assert_eq!(archive.len(), 25);
    assert!(archive.by_name("CHANGELOG.md").is_ok());
    archive.extract(&package).unwrap();
    assert_eq!(
        fs::read(package.join("LICENSE")).unwrap(),
        include_bytes!("../../../LICENSE").as_slice()
    );
    let sums = fs::read_to_string(root.join("SHA256SUMS.txt")).unwrap();
    for (name, path) in [
        ("HowlingDMM.exe", package.join("HowlingDMM.exe")),
        (&name, zip),
    ] {
        let hash = Sha256::digest(fs::read(path).unwrap());
        assert!(sums.lines().any(|line| line == format!("{hash:x}  {name}")));
    }
    let system = std::env::var_os("SystemRoot").unwrap();
    let path = std::env::join_paths([Path::new(&system).join("System32"), system.into()]).unwrap();
    for lang in howling_localization::Lang::ALL {
        let lang = lang.code();
        let capture = dir.join(format!("{lang}.png"));
        let mut cmd = Command::new(package.join("HowlingDMM.exe"));
        cmd.current_dir(dir)
            .arg(package.join("demo/Relay.dmm"))
            .env("PATH", &path)
            .env("HOWLING_DATA", dir.join("Профиль"))
            .env("HOWLING_CAPTURE", &capture)
            .env("HOWLING_LANG", lang)
            .env("HOWLING_QUERY", "relay");
        for (key, _) in std::env::vars_os() {
            if ["CARGO", "RUST"]
                .iter()
                .any(|prefix| key.to_string_lossy().starts_with(prefix))
            {
                cmd.env_remove(key);
            }
        }
        let start = Instant::now();
        let mut child = cmd.spawn().unwrap();
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                assert!(status.success());
                break;
            }
            if start.elapsed() > Duration::from_secs(30) {
                let _ = child.kill();
                let _ = child.wait();
                panic!("portable timed out");
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let bytes = fs::read(&capture).unwrap();
        // The documentation ships English screenshots only.
        let reference = match lang {
            "ru" => "37a2f9667247519751f8efd40665135b117f04e3e0a79533067ed24c91c83dab".to_owned(),
            "de" => "9786845d18dac2008b23c69482eb8868152dbf11e4ea5e4f06d51abc2c1fea05".to_owned(),
            "pl" => "a414b0458327eeb7b8b9ad181d93e3f5a20d348fc0d10bdf498c65dfbc0b2b5b".to_owned(),
            "es" => "fc765671e7c38725828dc0665108dbfae2ff9fb68da687df5ab6e8c089297ac9".to_owned(),
            "it" => "2427aec6d231627178a19503d8cea39e4c5a7e58e19ccbda066502a2cae01caa".to_owned(),
            "tr" => "a38bac9a16e3487c5c11f44f7230405bcf233bbc949d587acb2e8269db70ac40".to_owned(),
            "en" => {
                let frame = fs::read(package.join("docs/images/en.png")).unwrap();
                format!("{:x}", Sha256::digest(frame))
            }
            _ => panic!("Missing reference for {lang}"),
        };
        let decoder = png::Decoder::new(bytes.as_slice()).read_info().unwrap();
        assert_eq!((decoder.info().width, decoder.info().height), (1366, 768));
        let hash = format!("{:x}", Sha256::digest(&bytes));
        eprintln!("{lang} same_bytes={} sha256={hash}", hash == reference);
        if std::env::var_os("HOWLING_EXACT_FRAME").is_some() && hash != reference {
            let folder = temp.keep();
            panic!("Frame differs. Inspect {}", folder.display());
        }
    }
}

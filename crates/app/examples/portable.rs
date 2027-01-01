//! Build a clean Windows distribution from a fixed allow-list.
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fs, io::Write, path::Path, process::Command};
use zip::{ZipWriter, write::SimpleFileOptions};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn cargo(args: &[&str]) -> Result<String> {
    let out = Command::new(env!("CARGO")).args(args).output()?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned().into());
    }
    Ok(String::from_utf8(out.stdout)?)
}

fn notices() -> Result<String> {
    let tree = cargo(&[
        "tree",
        "--locked",
        "-p",
        "howling-app",
        "-e",
        "normal",
        "--prefix",
        "none",
        "--format",
        "{p}",
    ])?;
    let mut keys = tree
        .lines()
        .filter(|l| !l.starts_with("howling-"))
        .map(|l| l.split_whitespace().take(2).collect::<Vec<_>>().join(" "))
        .collect::<BTreeSet<_>>();
    let meta: serde_json::Value = serde_json::from_str(&cargo(&[
        "metadata",
        "--locked",
        "--filter-platform",
        "x86_64-pc-windows-msvc",
        "--format-version",
        "1",
    ])?)?;
    let mut output = String::from("HowlingDMM · third-party dependencies and font notices\n\n");
    for pkg in meta["packages"].as_array().unwrap() {
        let name = pkg["name"].as_str().unwrap();
        let key = format!("{name} v{}", pkg["version"].as_str().unwrap());
        if !keys.remove(&key) {
            continue;
        }
        let dir = Path::new(pkg["manifest_path"].as_str().unwrap())
            .parent()
            .unwrap();
        output.push_str(&format!(
            "\n--- {key} | {} | {} ---\n",
            pkg["license"].as_str().unwrap_or_default(),
            pkg["repository"].as_str().unwrap_or_default()
        ));
        let mut files = vec![];
        for entry in dir.read_dir()? {
            let path = entry?.path();
            let title = path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .to_ascii_uppercase();
            if path.is_file()
                && ["LICEN", "COPYING", "NOTICE", "UNLICENSE"]
                    .iter()
                    .any(|s| title.starts_with(s))
            {
                files.push(path)
            }
        }
        if name == "epaint_default_fonts" {
            for entry in dir.join("fonts").read_dir()? {
                let p = entry?.path();
                if p.extension().is_some_and(|ext| ext == "txt") {
                    files.push(p)
                }
            }
        }
        if !files.iter().any(|p| p.parent() == Some(dir)) {
            let terms = match pkg["license"].as_str() {
                Some(
                    "MIT OR Apache-2.0"
                    | "Apache-2.0"
                    | "(MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0",
                ) => "Apache-2.0. See the Apache License, Version 2.0 included under ab_glyph.",
                Some("BSL-1.0") => {
                    "BSL-1.0. See the Boost Software License included under error-code."
                }
                Some("CC0-1.0") => {
                    "CC0 public domain dedication. https://creativecommons.org/publicdomain/zero/1.0/legalcode"
                }
                _ => return Err(format!("Missing license for {key}").into()),
            };
            output.push_str(&format!("{}\n{terms}\n", pkg["authors"]));
        }
        files.sort();
        for path in files {
            output.push_str(&format!(
                "\n{}\n{}\n",
                path.file_name().unwrap().to_string_lossy(),
                fs::read_to_string(&path)?
            ));
        }
    }
    if !keys.is_empty() {
        return Err(format!("Review required: {keys:?}").into());
    }
    Ok(output)
}

fn build() -> Result<Vec<u8>> {
    let base = std::env::current_dir()?;
    let home = std::env::var("USERPROFILE")?;
    let target = base.join("target/portable");
    let flags = format!(
        "--remap-path-prefix={home}=profile\x1f--remap-path-prefix={}=workspace\x1f-C\x1flink-arg=/PDBALTPATH:HowlingDMM.pdb",
        base.display()
    );
    let status = Command::new(env!("CARGO"))
        .args([
            "build",
            "--release",
            "--locked",
            "--bin",
            "HowlingDMM",
            "--target-dir",
        ])
        .arg(&target)
        .env("CARGO_ENCODED_RUSTFLAGS", flags)
        .status()?;
    if !status.success() {
        return Err("Build failed".into());
    }
    let bytes = fs::read(target.join("release/HowlingDMM.exe"))?;
    for path in [&home, &home.replace('\\', "/")] {
        let wide = path
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>();
        for pattern in [path.as_bytes(), wide.as_slice()] {
            if bytes
                .windows(pattern.len())
                .any(|s| s.eq_ignore_ascii_case(pattern))
            {
                return Err("Personal path in binary".into());
            }
        }
    }
    Ok(bytes)
}
fn main() -> Result<()> {
    let dir = if std::env::var_os("HOWLING_VERSIONED").is_some() {
        Path::new("dist").join(env!("CARGO_PKG_VERSION"))
    } else {
        Path::new("dist").to_owned()
    };
    fs::create_dir_all(&dir)?;
    fs::copy("LICENSE", dir.join("LICENSE"))?;
    let licenses = notices()?;
    fs::write(dir.join("THIRD-PARTY.txt"), licenses.as_bytes())?;
    if std::env::args().any(|s| s == "--notices") {
        return Ok(());
    }
    let exe = build()?;
    let name = format!(
        "HowlingDMM-{}-windows-x64-portable.zip",
        env!("CARGO_PKG_VERSION")
    );
    let mut archive = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (file, data) in [
        ("HowlingDMM.exe", exe.as_slice()),
        ("THIRD-PARTY.txt", licenses.as_bytes()),
    ] {
        archive.start_file(file, options)?;
        archive.write_all(data)?;
    }
    for file in [
        "LICENSE",
        "CHANGELOG.md",
        "README.md",
        "README.ru.md",
        "docs/performance.md",
        "docs/images/howlingvoid.png",
        "docs/images/stack.png",
        "docs/images/eraser.png",
        "docs/images/variables.png",
        "docs/images/controls.png",
        "docs/images/rooms.png",
        "docs/images/en.png",
        "docs/images/prefabs.png",
        "docs/images/welcome.png",
        "demo/prefabs/Bridge.dmm",
        "demo/prefabs/Botany.dmm",
        "demo/prefabs/Consoles.dmm",
        "demo/prefabs/Storage.dmm",
        "demo/Relay.dme",
        "demo/relay.dm",
        "demo/relay.dmi",
        "demo/Relay.dmm",
        "demo/Relay.png",
    ] {
        archive.start_file(file, options)?;
        archive.write_all(&fs::read(file)?)?;
    }
    let bytes = archive.finish()?.into_inner();
    fs::write(dir.join("HowlingDMM.exe"), &exe)?;
    fs::write(dir.join(&name), &bytes)?;
    let sums = format!(
        "{:x}  HowlingDMM.exe\n{:x}  {name}\n",
        Sha256::digest(&exe),
        Sha256::digest(&bytes)
    );
    fs::write(dir.join("SHA256SUMS.txt"), &sums)?;
    print!("{sums}");
    Ok(())
}

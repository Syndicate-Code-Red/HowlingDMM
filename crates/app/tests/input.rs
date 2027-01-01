#![cfg(feature = "gui-test")]
use std::{
    fs,
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

/// Time until a real stroke has committed and eframe has delivered the GPU image.
/// Process launch, parsing and the event driver are all included.
#[test]
#[ignore = "local project, desktop at 100% and GPU required"]
fn time_to_first_stroke() {
    let dir = tempfile::tempdir().unwrap();
    let exe = dir.path().join("HowlingDMM.exe");
    fs::copy(env!("CARGO_BIN_EXE_HowlingDMM"), &exe).unwrap();
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../local/project");
    let input = base.join("_maps/map_files/NebulaStation/NebulaStation.dmm");
    let mut measurements = vec![];
    for round in 0..6 {
        let profile = dir.path().join(round.to_string());
        fs::create_dir(&profile).unwrap();
        let log = profile.join("trace.log");
        let copy = profile.join("station.dmm");
        fs::copy(&input, &copy).unwrap();
        let mut cmd = Command::new(&exe);
        cmd.arg(base.join("tgstation.dme"))
            .arg(&copy)
            .env("HOWLING_DATA", &profile)
            .env("HOWLING_LANG", "ru")
            .env("HOWLING_QUERY", "/obj/structure/chair")
            .env("HOWLING_BENCH", "1")
            .env("HOWLING_LATENCY", "1")
            .env("HOWLING_CAPTURE", profile.join("canvas.png"))
            .env_remove("HOWLING_DPI")
            .env_remove("HOWLING_STRESS")
            .env("HOWLING_CLICKS", "960,540;wait;wait;wait;wait;wait")
            .stderr(Stdio::from(fs::File::create(&log).unwrap()));
        let start = Instant::now();
        let mut child = cmd.spawn().unwrap();
        let mut ready = None;
        loop {
            let text = fs::read_to_string(&log).unwrap_or_default();
            if ready.is_none() && text.contains("expected=1 observed=1 size=[1920, 1080]") {
                ready = Some(start.elapsed().as_millis());
            }
            if let Some(status) = child.try_wait().unwrap() {
                assert!(status.success() && ready.is_some(), "{text}");
                break;
            }
            if start.elapsed() > Duration::from_secs(30) {
                let _ = child.kill();
                let _ = child.wait();
                panic!("stroke timeout {text}");
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let ms = ready.unwrap();
        eprintln!("round={round} first_visible_ms={ms}");
        if round != 0 {
            measurements.push(ms);
        }
        assert!(fs::read(&input).unwrap() == fs::read(&copy).unwrap());
    }
    measurements.sort_unstable();
    eprintln!("median_ms={}", measurements[2]);
}
#[test]
#[ignore = "local project, desktop at 100% and GPU required"]
fn brush_to_readback() {
    let dir = tempfile::tempdir().unwrap();
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../local/project");
    let input = base.join("_maps/map_files/NebulaStation/NebulaStation.dmm");
    let map = dir.path().join("station.dmm");
    fs::copy(&input, &map).unwrap();
    let log = dir.path().join("trace.log");
    let mut script = String::from("wait;wait");
    for n in 0..110 {
        script.push_str(&format!(";{},{}", 420 + n % 22 * 35, 280 + n / 22 * 35));
    }
    script.push_str(";wait;wait;wait;wait");
    let mut child = Command::new(env!("CARGO_BIN_EXE_HowlingDMM"))
        .arg(base.join("tgstation.dme"))
        .arg(&map)
        .env("HOWLING_DATA", dir.path())
        .env("HOWLING_LANG", "ru")
        .env("HOWLING_QUERY", "/obj/structure/chair")
        .env("HOWLING_LATENCY", "1")
        .env("HOWLING_CAPTURE", dir.path().join("end.png"))
        .env_remove("HOWLING_DPI")
        .env_remove("HOWLING_STRESS")
        .env("HOWLING_CLICKS", script)
        .stderr(Stdio::from(fs::File::create(&log).unwrap()))
        .spawn()
        .unwrap();
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(status.success());
            break;
        }
        if start.elapsed() > Duration::from_secs(60) {
            let _ = child.kill();
            let _ = child.wait();
            panic!("brush timeout");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let text = fs::read_to_string(log).unwrap();
    let mut micros = Vec::new();
    for line in text.lines().filter(|l| l.starts_with("readback_us=")) {
        let n = micros.len() + 1;
        assert!(
            line.contains(&format!("expected={n} observed={n} size=[1920, 1080]")),
            "{line}"
        );
        micros.push(
            line.split_whitespace()
                .next()
                .unwrap()
                .trim_start_matches("readback_us=")
                .parse::<u64>()
                .unwrap(),
        );
    }
    assert_eq!(micros.len(), 110);
    let warm = &mut micros[10..];
    warm.sort_unstable();
    eprintln!(
        "brush_us n=100 p50={} p95={} p99={} max={}",
        warm[49], warm[94], warm[98], warm[99]
    );
    assert!(fs::read(input).unwrap() == fs::read(map).unwrap());
}

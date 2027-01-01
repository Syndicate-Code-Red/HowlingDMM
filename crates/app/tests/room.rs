#![cfg(feature = "gui-test")]
use howling_assets::Atlas;
use howling_core::*;
use howling_environment::Environment;
use howling_formats::Source;
use std::path::Path;

fn verify(input: &[u8], bytes: Vec<u8>) {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../local");
    let map = Source::read(bytes).unwrap().map;
    let original = Source::read(input.to_vec()).unwrap().map;
    let env = Environment::read(&base.join("project/tgstation.dme")).unwrap();
    assert_eq!(map.size(), original.size());
    assert_eq!(original.differences(&map).len(), 30);
    let atlas = Atlas::build(&env, &map);
    for x in 0..6 {
        for y in 0..5 {
            let from = Pos::new(123 + x, 75 + y, 1);
            let to = Pos::new(126 + y, 76 + 5 - x, 2);
            let before = original.get(from).unwrap();
            let after = map.get(to).unwrap();
            assert_eq!(before.len(), after.len());
            for (a, b) in before.iter().zip(after.iter()) {
                assert_eq!(a.path, b.path);
                if a.kind() != "area" {
                    assert!(atlas.sprites.contains_key(b));
                    assert!(!atlas.errors.contains_key(b), "{} {to:?}", b.path);
                }
            }
        }
    }
    let seat = &map.get(Pos::new(128, 79, 2)).unwrap()[4];
    assert_eq!(seat.path.as_ref(), "/obj/structure/chair");
    assert_eq!(seat.get("name"), Some("\"Relay 09\""));
    assert_eq!(seat.get("dir"), Some("8"));
    assert!(atlas.sprites[seat].directional);
}
#[test]
#[ignore = "isolated station, desktop at 100% DPI and GPU required"]
fn check_merge_results() {
    let (input, outputs) = fixture();
    let base = Source::read(input.clone()).unwrap();
    let expected = Source::read(outputs[0].clone()).unwrap().map;
    for conflict in [false, true] {
        let mut ours = base.map.clone();
        if conflict {
            for (p, _) in base.map.differences(&expected).into_iter().take(15) {
                ours.set(
                    p,
                    Stack::from([
                        Atom::new("/obj/test/conflict"),
                        Atom::new("/turf/test"),
                        Atom::new("/area/test"),
                    ]),
                )
                .unwrap();
            }
        }
        let merged = howling_diff::merge(&base.map, &ours, &expected).unwrap();
        assert_eq!(merged.conflicts.len(), if conflict { 15 } else { 0 });
        let mut edits = merged.automatic;
        for row in merged.conflicts {
            edits.insert(row.pos, row.theirs);
        }
        let mut doc = howling_editor::Document::new(ours);
        doc.commit(0, edits).unwrap();
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("merge.dmm");
        howling_persistence::save_copy(&path, &base, doc.map()).unwrap();
        assert!(
            Source::read(std::fs::read(path).unwrap())
                .unwrap()
                .map
                .equivalent(&expected)
        );
    }
}
#[test]
#[ignore = "isolated station, desktop at 100% DPI and GPU required"]
fn check_room() {
    let (input, outputs) = fixture();
    assert!(outputs[0] == outputs[1]);
    verify(input, outputs[0].clone());
}
type Fixture = (Vec<u8>, Vec<Vec<u8>>);
fn fixture() -> &'static Fixture {
    static DATA: std::sync::OnceLock<Fixture> = std::sync::OnceLock::new();
    DATA.get_or_init(run_station)
}
#[test]
#[ignore = "isolated station, desktop at 100% DPI and GPU required"]
fn bilingual_station() {
    let _ = fixture();
}
fn run_station() -> Fixture {
    use std::{
        fs,
        process::{Command, Stdio},
        time::{Duration, Instant},
    };
    let project = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../local/project");
    let input = fs::read(project.join("_maps/map_files/NebulaStation/NebulaStation.dmm")).unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let exe = tmp.path().join("HowlingDMM.exe");
    fs::copy(env!("CARGO_BIN_EXE_HowlingDMM"), &exe).unwrap();
    let mut outputs = vec![];
    for (lang, script) in [
        (
            "ru",
            r#"Ctrl+F;wait;490,621;text=/obj/structure/chair;622,620;935,621;wait;wait;100,687;1020,620;M;D635,470;U745,383;Ctrl+C;PageUp;Ctrl+R;705,445;Escape;R756,383;wait;837,517;wait;1159,547;text="Relay 09";1167,614;Ctrl+Z;Ctrl+Y;Ctrl+Shift+D;wait;wait;Ctrl+Alt+S;wait;wait"#,
        ),
        (
            "en",
            r#"Ctrl+F;wait;490,621;text=/obj/structure/chair;583,620;850,621;wait;wait;100,687;896,620;M;D635,470;U745,383;Ctrl+C;PageUp;Ctrl+R;705,445;Escape;R756,383;wait;837,517;wait;1159,547;text="Relay 09";1167,614;Ctrl+Z;Ctrl+Y;Ctrl+Shift+D;wait;wait;Ctrl+Alt+S;wait;wait"#,
        ),
    ] {
        let dir = tmp.path().join(lang);
        fs::create_dir(&dir).unwrap();
        let original = dir.join("station.dmm");
        fs::write(&original, &input).unwrap();
        let output = dir.join("room.dmm");
        for (stage, path, events) in [
            ("edit", &original, script),
            ("reopen", &output, "Ctrl+Shift+D;wait;wait"),
        ] {
            let log = dir.join(format!("{stage}.log"));
            let screenshot = dir.join(format!("{stage}.png"));
            let start = Instant::now();
            let mut child = Command::new(&exe)
                .arg(project.join("tgstation.dme"))
                .arg(path)
                .env("HOWLING_DATA", &dir)
                .env("HOWLING_LANG", lang)
                .env("HOWLING_CAPTURE", &screenshot)
                .env("HOWLING_CLICKS", events)
                .env("HOWLING_TEST_COPY", &output)
                .env_remove("HOWLING_QUERY")
                .env_remove("HOWLING_BENCH")
                .env_remove("HOWLING_DPI")
                .env_remove("HOWLING_STRESS")
                .env_remove("HOWLING_LATENCY")
                .stderr(Stdio::from(fs::File::create(&log).unwrap()))
                .spawn()
                .unwrap();
            loop {
                if let Some(status) = child.try_wait().unwrap() {
                    assert!(status.success());
                    break;
                }
                if start.elapsed() > Duration::from_secs(40) {
                    let _ = child.kill();
                    let _ = child.wait();
                    panic!("{lang} {stage} timed out");
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            eprintln!("{lang} {stage} {:?}", start.elapsed());
            let text = fs::read_to_string(log).unwrap();
            if stage == "edit" {
                assert!(text.contains("diff rows=30 dirty=true"), "{text}");
            }
            assert!(text.contains("diff rows=0 dirty=false"), "{text}");
            assert!(screenshot.exists());
        }
        assert_eq!(fs::read(original).unwrap(), input);
        let bytes = fs::read(output).unwrap();
        verify(&input, bytes.clone());
        outputs.push(bytes);
    }
    (input, outputs)
}

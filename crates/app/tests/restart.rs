#![cfg(feature = "gui-test")]
use howling_formats::Source;
use std::{
    fs,
    path::Path,
    process::{Child, Command, Stdio},
    thread::sleep,
    time::{Duration, Instant},
};

fn wait(child: &mut Child, predicate: impl Fn() -> bool) {
    let start = Instant::now();
    loop {
        if predicate() {
            return;
        }
        if start.elapsed() > Duration::from_secs(18) || child.try_wait().unwrap().is_some() {
            let _ = child.kill();
            let _ = child.wait();
            panic!("GUI did not reach expected state");
        }
        sleep(Duration::from_millis(30));
    }
}

#[test]
#[ignore = "desktop and GPU required"]
fn recover_after_forced_exit() {
    let demo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo");
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let map = dir.join("Тест восстановления.dmm");
    fs::copy(demo.join("Relay.dmm"), &map).unwrap();
    let original = fs::read(&map).unwrap();
    let src = Source::read(original.clone()).unwrap();
    let exe = dir.join("HowlingDMM.exe");
    fs::copy(env!("CARGO_BIN_EXE_HowlingDMM"), &exe).unwrap();
    let mut launch = Command::new(exe);
    launch
        .arg(demo.join("Relay.dme"))
        .arg(&map)
        .env("HOWLING_DATA", dir)
        .env("HOWLING_LANG", "ru")
        .env("HOWLING_QUERY", "/obj/relay/seat")
        .env_remove("HOWLING_CAPTURE")
        .env_remove("HOWLING_STRESS")
        .env_remove("HOWLING_DPI")
        .env_remove("HOWLING_LATENCY");
    let file = dir.join("first.log");
    let mut first = launch
        .stderr(Stdio::from(fs::File::create(&file).unwrap()))
        .env("HOWLING_CLICKS", "wait;wait;692,431;wait")
        .spawn()
        .unwrap();
    wait(&mut first, || {
        fs::read_to_string(&file)
            .unwrap_or_default()
            .contains("journal rev=1 durable_us=")
    });
    first.kill().unwrap();
    first.wait().unwrap();
    assert_eq!(fs::read(&map).unwrap(), original);
    let list =
        howling_persistence::journal::discover_for(&dir.join("HowlingDMM/recovery"), &map, &src)
            .unwrap();
    assert_eq!(list.len(), 1);
    let edits = src.map.differences(&list[0].map);
    assert_eq!(edits.len(), 1);
    assert!(
        edits[0]
            .1
            .iter()
            .any(|a| a.path.as_ref() == "/obj/relay/seat")
    );
    let copy = dir.join("Версия.dmm");
    let mut second = launch
        .stderr(Stdio::inherit())
        .env("HOWLING_CAPTURE", dir.join("second.png"))
        .env("HOWLING_TEST_COPY", &copy)
        .env(
            "HOWLING_CLICKS",
            "wait;wait;wait;wait;536,389;wait;wait;Ctrl+Z;Ctrl+Y;Ctrl+Alt+S;wait;wait",
        )
        .spawn()
        .unwrap();
    wait(&mut second, || copy.exists());
    let saved = Source::read(fs::read(&copy).unwrap()).unwrap();
    assert!(saved.map.equivalent(&list[0].map));
    assert_eq!(fs::read(&map).unwrap(), original);
    assert!(second.wait().unwrap().success());
    assert!(list[0].file.exists());
    assert!(
        howling_persistence::journal::discover_for(&dir.join("HowlingDMM/recovery"), &map, &src)
            .unwrap()
            .is_empty()
    );
}
#[test]
#[ignore = "desktop and GPU required"]
fn lost_device_with_unavailable_journal() {
    let demo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo");
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let map = dir.join("station.dmm");
    let original = fs::read(demo.join("Relay.dmm")).unwrap();
    fs::write(&map, &original).unwrap();
    fs::create_dir(dir.join("HowlingDMM")).unwrap();
    // A regular file prevents creation of journal subdirectories.
    fs::write(dir.join("HowlingDMM/recovery"), b"occupied").unwrap();
    let log = dir.join("exit.log");
    let mut child = Command::new(env!("CARGO_BIN_EXE_HowlingDMM"))
        .arg(demo.join("Relay.dme"))
        .arg(&map)
        .env("HOWLING_DATA", dir)
        .env("TEMP", dir)
        .env("TMP", dir)
        .env("HOWLING_TEST_LOSS", "1")
        .env("HOWLING_LANG", "en")
        .env("HOWLING_QUERY", "/obj/relay/seat")
        .env_remove("HOWLING_STRESS")
        .env_remove("HOWLING_CAPTURE")
        .env_remove("HOWLING_DPI")
        .env_remove("HOWLING_LATENCY")
        .env("HOWLING_CLICKS", "wait;wait;692,431;wait")
        .stderr(Stdio::from(fs::File::create(&log).unwrap()))
        .spawn()
        .unwrap();
    wait(&mut child, || {
        fs::read_to_string(&log)
            .unwrap_or_default()
            .contains("Emergency DMM copy")
    });
    assert!(child.wait().unwrap().success());
    let saved = fs::read_dir(dir)
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.path().join("Recovery.dmm"))
        .find(|p| p.exists())
        .unwrap();
    let recovered = Source::read(fs::read(saved).unwrap()).unwrap();
    assert_eq!(fs::read(&map).unwrap(), original);
    let edits = Source::read(original)
        .unwrap()
        .map
        .differences(&recovered.map);
    assert_eq!(edits.len(), 1);
    assert!(
        edits[0]
            .1
            .iter()
            .any(|a| a.path.as_ref() == "/obj/relay/seat")
    );
}
#[test]
#[ignore = "desktop at 100% DPI and GPU required"]
fn replacement_exclusion_and_single_undo() {
    let demo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo");
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let input = dir.join("station.dmm");
    let original = fs::read(demo.join("Relay.dmm")).unwrap();
    fs::write(&input, &original).unwrap();
    let output = dir.join("edited.dmm");
    let log = dir.join("actions.log");
    let mut child = Command::new(env!("CARGO_BIN_EXE_HowlingDMM"))
        .arg(demo.join("Relay.dme")).arg(&input)
        .env("HOWLING_DATA", dir)
        .env("HOWLING_LANG", "ru")
        .env("HOWLING_CLICKS", "Ctrl+F;wait;490,621;text=/obj/relay/seat;622,620;935,621;wait;wait;15,684;294,654;text=/obj/relay/plant;605,652;wait;494,651;wait;wait;605,652;wait;Ctrl+Z;wait;Ctrl+Y;wait;Ctrl+Alt+S;wait;wait")
        .env("HOWLING_TEST_COPY", &output)
        .env("HOWLING_CAPTURE", dir.join("end.png"))
        .env_remove("HOWLING_STRESS").env_remove("HOWLING_QUERY")
        .env_remove("HOWLING_DPI").env_remove("HOWLING_LATENCY")
        .stderr(Stdio::from(fs::File::create(&log).unwrap())).spawn().unwrap();
    wait(&mut child, || dir.join("end.png").is_file());
    assert!(child.wait().unwrap().success());
    let events = fs::read_to_string(log).unwrap();
    assert!(
        events.contains("command=494,651 rev=0 dirty=false"),
        "{events}"
    );
    assert!(events.contains("command=Ctrl+Z rev=1 dirty=true"));
    assert!(events.contains("command=Ctrl+Y rev=2 dirty=false"));
    assert_eq!(fs::read(input).unwrap(), original);
    let mut expected = Source::read(original).unwrap().map;
    let mut count = 0;
    for p in expected.size().positions() {
        let mut stack = expected.get(p).unwrap().to_vec();
        let mut changed = false;
        for atom in &mut stack {
            if atom.path.as_ref() == "/obj/relay/seat" && p != howling_core::Pos::new(10, 4, 1) {
                atom.path = "/obj/relay/plant".into();
                count += 1;
                changed = true;
            }
        }
        if changed {
            expected.set(p, stack.into()).unwrap();
        }
    }
    assert_eq!(count, 11);
    assert!(
        Source::read(fs::read(output).unwrap())
            .unwrap()
            .map
            .equivalent(&expected)
    );
}
#[test]
#[ignore = "desktop at 100% DPI and GPU required"]
fn saved_prefab_reopens_rotates_and_keeps_floors() {
    let demo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo");
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let original = fs::read(demo.join("Relay.dmm")).unwrap();
    let map = dir.join("station.dmm");
    fs::write(&map, &original).unwrap();
    let output = dir.join("changed.dmm");
    for (stage, script) in [
        (
            "create",
            "M;D581,339;U792,208;Ctrl+Shift+B;wait;text=Мостик;Enter;wait;wait;H475,515",
        ),
        (
            "place",
            "P;wait;wait;wait;46,308;wait;wait;R58,266;wait;104,328;Escape;Alt+1;wait;wait;Ctrl+R;935,355;wait;1244,345;wait;475,515;Ctrl+Z;Ctrl+Y;Ctrl+Alt+S;wait;wait",
        ),
    ] {
        let log = dir.join(format!("{stage}.txt"));
        let capture = dir.join(format!("{stage}.png"));
        let mut child = Command::new(env!("CARGO_BIN_EXE_HowlingDMM"))
            .arg(demo.join("Relay.dme"))
            .arg(&map)
            .env("HOWLING_DATA", dir)
            .env("HOWLING_TEST_COPY", &output)
            .env("HOWLING_LANG", "ru")
            .env("HOWLING_CLICKS", script)
            .env("HOWLING_CAPTURE", &capture)
            .env_remove("HOWLING_STRESS")
            .env_remove("HOWLING_QUERY")
            .env_remove("HOWLING_TEST_LOSS")
            .env_remove("HOWLING_DPI")
            .env_remove("HOWLING_LATENCY")
            .stderr(Stdio::from(fs::File::create(&log).unwrap()))
            .spawn()
            .unwrap();
        wait(&mut child, || capture.exists());
        assert!(child.wait().unwrap().success());
        let events = fs::read_to_string(log).unwrap();
        let dmm = dir.join("HowlingDMM/rooms/Мостик.dmm");
        assert!(
            dmm.exists() && dmm.with_extension("png").exists(),
            "{events}"
        );
        let room = Source::read(fs::read(dmm).unwrap()).unwrap();
        assert_eq!(room.map.size(), howling_core::Pos::new(7, 5, 1));
        if stage == "place" {
            for event in [
                "command=Ctrl+R rev=0 dirty=false tool=Paste",
                "command=1244,345 rev=0",
                "command=Ctrl+Z rev=1",
                "command=Ctrl+Y rev=2 dirty=false",
                "command=Ctrl+Alt+S rev=3",
            ] {
                assert!(events.contains(event), "{events}");
            }
        }
    }
    assert_eq!(fs::read(map).unwrap(), original);
    let base = Source::read(original).unwrap().map;
    let result = Source::read(fs::read(output).unwrap()).unwrap().map;
    let delta = base.differences(&result);
    assert_eq!(delta.len(), 8);
    for (p, stack) in delta {
        let original = base.get(p).unwrap();
        assert_eq!(stack.len(), original.len() + 1);
        assert!(stack.ends_with(&original[original.len() - 2..]));
        assert!((5..=9).contains(&p.x) && (5..=11).contains(&p.y));
    }
}
#[test]
#[ignore = "desktop at 100% DPI and GPU required"]
fn mapper_shortcuts() {
    let demo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo");
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let output = dir.join("edited.dmm");
    let capture = dir.join("frame.png");
    let log = dir.join("events.txt");
    let mut child=Command::new(env!("CARGO_BIN_EXE_HowlingDMM"))
        .arg(demo.join("Relay.dme")).arg(demo.join("Relay.dmm"))
        .env("HOWLING_DATA",dir).env("HOWLING_TEST_COPY",&output)
        .env("HOWLING_LANG","ru").env("HOWLING_CAPTURE",&capture)
        .env("HOWLING_CLICKS","3;hold=S;627,293;release=S;1;475,515;hold=D;475,515;release=D;2;D475,515;U540,481;4;D475,515;U602,515;hold=R;401,263;release=R;3;D475,515;U540,481;Ctrl+D;ArrowUp;ArrowDown;Ctrl+3;Ctrl+3;Ctrl+Z;Ctrl+Shift+Z;Ctrl+Alt+S;wait;wait")
        .stderr(Stdio::from(fs::File::create(&log).unwrap())).spawn().unwrap();
    wait(&mut child, || capture.exists());
    assert!(child.wait().unwrap().success());
    let events = fs::read_to_string(log).unwrap();
    for step in [
        "command=1 rev=0 dirty=false tool=Select",
        "command=release=D rev=2",
        "command=4 rev=3",
        "command=release=R rev=5",
        "center=[11.5, 8.5] selection=None",
        "command=Ctrl+Alt+S rev=7",
    ] {
        assert!(events.contains(step), "{events}");
    }
    let map = Source::read(fs::read(output).unwrap()).unwrap().map;
    for (x, y) in [(9, 5), (6, 5), (7, 5), (5, 6), (6, 6), (7, 6), (3, 13)] {
        assert_eq!(
            map.get(howling_core::Pos::new(x, y, 1)).unwrap()[0]
                .path
                .as_ref(),
            "/obj/relay/seat"
        );
    }
}
#[test]
#[ignore = "desktop at 100% DPI and GPU required"]
fn menus_variants_and_search() {
    use howling_core::Pos;
    let demo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo");
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let original = fs::read(demo.join("Relay.dmm")).unwrap();
    let input = dir.join("input.dmm");
    fs::write(&input, &original).unwrap();
    for (stage, script) in [
        (
            "object",
            "R627,294;wait;wait;H758,332;758,332;wait;wait;838,506;wait;wait;Escape;Ctrl+Z;Ctrl+Y;hold=S;627,294;release=S;V;wait;wait;wait;587,217;wait;7;wait;475,515;Ctrl+Alt+S;wait;wait",
        ),
        ("reopen", "7;475,515;Ctrl+Alt+S;wait;wait"),
        (
            "palette",
            "F;wait;text=seat;Enter;wait;wait;wait;65,648;wait;wait;902,520;wait;wait;Ctrl+Alt+S;wait;wait",
        ),
        (
            "delete",
            "Ctrl+F;wait;text=/obj/relay/seat;Enter;wait;wait;F3;F3;Shift+F3;702,654;wait;492,651;wait;wait;wait;612,653;wait;wait;Ctrl+Z;Ctrl+Y;Ctrl+Alt+S;wait;wait",
        ),
        (
            "fields",
            r#"Ctrl+I;wait;wait;F;wait;text=seat;Enter;wait;wait;wait;350,542;Ctrl+A;text="Desk 01";322,579;wait;wait;902,520;wait;R914,294;wait;wait;944,332;wait;wait;350,542;Ctrl+A;text="Desk 02";322,579;wait;wait;Ctrl+Z;Ctrl+Y;Ctrl+Alt+S;wait;wait"#,
        ),
        (
            "erase",
            "434,84;hold=D;627,294;release=D;wait;Ctrl+3;hold=D;627,294;release=D;wait;E;336,201;Ctrl+2;370,201;Ctrl+Z;Ctrl+Y;Ctrl+Shift+0;Ctrl+Alt+S;wait;wait",
        ),
        (
            "maps",
            "Ctrl+Shift+O;wait;wait;wait;text=Bridge;Enter;wait;wait;wait;Ctrl+Tab;wait;Ctrl+Tab;wait;3;wait",
        ),
    ] {
        let log = dir.join(format!("{stage}.txt"));
        let capture = dir.join(format!("{stage}.png"));
        let output = dir.join(format!("{stage}.dmm"));
        let mut child = Command::new(env!("CARGO_BIN_EXE_HowlingDMM"))
            .arg(demo.join("Relay.dme"))
            .arg(if stage == "palette" {
                dir.join("reopen.dmm")
            } else {
                input.clone()
            })
            .env(
                "HOWLING_DATA",
                dir.join(if stage == "reopen" { "object" } else { stage }),
            )
            .env("HOWLING_TEST_SETTINGS", "1")
            .env("HOWLING_TEST_COPY", &output)
            .env("HOWLING_LANG", "ru")
            .env("HOWLING_CAPTURE", &capture)
            .env("HOWLING_CLICKS", script)
            .stderr(Stdio::from(fs::File::create(&log).unwrap()))
            .spawn()
            .unwrap();
        wait(&mut child, || capture.exists());
        assert!(child.wait().unwrap().success());
        let events = fs::read_to_string(log).unwrap();
        if stage == "maps" {
            assert!(
                events.contains("tool=Select z=1 center=[3.5, 2.5]"),
                "{events}"
            );
            continue;
        }
        let map = Source::read(fs::read(output).unwrap()).unwrap().map;
        let base = Source::read(original.clone()).unwrap().map;
        if stage == "palette" {
            assert_eq!(map.differences(&base).len(), 2, "{events}");
            assert_eq!(
                map.get(Pos::new(19, 5, 1)).unwrap()[0].get("dir"),
                Some("4")
            );
        } else if stage == "fields" {
            assert_eq!(map.differences(&base).len(), 2, "{events}");
            assert_eq!(
                map.get(Pos::new(19, 5, 1)).unwrap()[0].get("name"),
                Some("\"Desk 01\"")
            );
            assert_eq!(
                map.get(Pos::new(19, 12, 1)).unwrap()[0].get("name"),
                Some("\"Desk 02\"")
            );
            assert!(events.contains("command=Ctrl+Alt+S rev=4"), "{events}");
        } else if stage == "erase" {
            assert_eq!(map.differences(&base).len(), 3, "{events}");
            let cell = |x, y| {
                map.get(Pos::new(x, y, 1))
                    .unwrap()
                    .iter()
                    .map(|a| a.path.as_ref())
                    .collect::<Vec<_>>()
            };
            assert_eq!(cell(10, 12), ["/turf/deck", "/area/relay"]);
            assert_eq!(cell(1, 15), ["/turf/deck", "/area/garden"]);
            assert_eq!(cell(2, 15), ["/turf/bulkhead", "/area/relay"]);
        } else if stage == "reopen" {
            assert_eq!(map.differences(&base).len(), 1);
            let brush = &map.get(Pos::new(5, 5, 1)).unwrap()[0];
            assert_eq!(brush.path.as_ref(), "/obj/relay/seat");
            assert_eq!(brush.get("dir"), Some("4"));
        } else if stage == "object" {
            assert_eq!(map.differences(&base).len(), 2);
            let seat = map.get(Pos::new(10, 12, 1)).unwrap();
            assert_eq!(seat.len(), 4);
            assert_eq!(seat[0], seat[1]);
            assert_eq!(map.get(Pos::new(5, 5, 1)).unwrap()[0].get("dir"), Some("4"));
        } else {
            assert!(events.contains("command=Ctrl+Alt+S rev=3"), "{events}");
            assert!(events.contains("center=[9.5, 3.5]"), "{events}");
            assert_eq!(map.differences(&base).len(), 12);
            for (p, stack) in base.differences(&map) {
                let before = base.get(p).unwrap();
                assert_eq!(before[0].path.as_ref(), "/obj/relay/seat");
                assert_eq!(&before[1..], stack.as_ref());
            }
        }
    }
    assert_eq!(fs::read(input).unwrap(), original);
}

#[test]
#[ignore = "desktop at 100% DPI and GPU required"]
fn language_menu_and_restart() {
    let demo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo");
    let temp = tempfile::tempdir().unwrap();
    for (index, lang) in howling_localization::Lang::ALL.into_iter().enumerate() {
        let dir = temp.path().join(lang.code());
        fs::create_dir(&dir).unwrap();
        for first in [true, false] {
            let capture = dir.join(if first { "switch.png" } else { "restart.png" });
            let mut cmd = Command::new(env!("CARGO_BIN_EXE_HowlingDMM"));
            cmd.arg(demo.join("Relay.dme"))
                .arg(demo.join("Relay.dmm"))
                .env("HOWLING_DATA", &dir)
                .env("HOWLING_TEST_SETTINGS", "1")
                .env("HOWLING_CAPTURE", &capture)
                .env_remove("HOWLING_LANG")
                .stderr(Stdio::null());
            if first {
                cmd.env("HOWLING_LANG", if index == 0 { "ru" } else { "en" })
                    .env(
                        "HOWLING_CLICKS",
                        format!("1334,18;wait;wait;1270,{};wait;wait;wait", 54 + index * 35),
                    );
            } else {
                cmd.env("HOWLING_CLICKS", "wait;wait;wait");
            }
            let mut child = cmd.spawn().unwrap();
            wait(&mut child, || capture.exists());
            assert!(child.wait().unwrap().success());
            let settings: serde_json::Value =
                serde_json::from_slice(&fs::read(dir.join("HowlingDMM/settings-v1.json")).unwrap())
                    .unwrap();
            assert_eq!(settings["language"], lang.code(), "{lang:?}, first={first}");
        }
    }
}

//! Windows comparison of separate processes, no input injection.
#[cfg(not(windows))]
fn main() {}
#[cfg(windows)]
fn main() {
    win::run().unwrap()
}

#[cfg(windows)]
mod win {
    use std::{
        fs,
        os::windows::io::AsRawHandle,
        path::Path,
        process::Command,
        thread::sleep,
        time::{Duration, Instant},
    };
    use windows_sys::Win32::{
        Foundation::*,
        System::{ProcessStatus::*, Threading::*},
        UI::WindowsAndMessaging::*,
    };
    struct Probe {
        pid: u32,
        window: HWND,
        title: String,
    }
    unsafe extern "system" fn visit(hwnd: HWND, arg: LPARAM) -> i32 {
        // SAFETY: EnumWindows runs the callback synchronously on the calling thread.
        unsafe {
            let p = &mut *(arg as *mut Probe);
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == p.pid && IsWindowVisible(hwnd) != 0 {
                let mut title = [0u16; 512];
                let n = GetWindowTextW(hwnd, title.as_mut_ptr(), 512);
                if n > 0 {
                    p.window = hwnd;
                    p.title = String::from_utf16_lossy(&title[..n as usize]);
                    return 0;
                }
            }
            1
        }
    }
    fn stats(handle: HANDLE) -> (u64, usize) {
        let mut times = [FILETIME::default(); 4];
        let mut mem = PROCESS_MEMORY_COUNTERS::default();
        let [start, end, kernel, user] = &mut times;
        // SAFETY: live child handle, correctly sized output buffers.
        unsafe {
            assert_ne!(GetProcessTimes(handle, start, end, kernel, user), 0);
            assert_ne!(
                GetProcessMemoryInfo(
                    handle,
                    &mut mem,
                    std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32
                ),
                0
            );
        }
        let ticks = |t: &FILETIME| (u64::from(t.dwHighDateTime) << 32) + u64::from(t.dwLowDateTime);
        (ticks(kernel) + ticks(user), mem.PeakWorkingSetSize)
    }
    pub fn run() -> Result<(), Box<dyn std::error::Error>> {
        let args: Vec<_> = std::env::args_os().skip(1).collect();
        assert_eq!(
            args.len(),
            4,
            "HowlingDMM.exe comparator-copy.exe project.dme map.dmm"
        );
        let name = Path::new(&args[3]).file_name().unwrap().to_string_lossy();
        println!(
            "round,editor,title_ms,client_width,client_height,peak_bytes,idle_core_percent,close_ms"
        );
        let rounds = std::env::var("ROUNDS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(6);
        for round in 0..rounds {
            let profile = tempfile::tempdir()?;
            let base = profile.path();
            let roaming = base.join("AppData/Roaming");
            let local = base.join("AppData/Local");
            fs::create_dir_all(&local)?;
            fs::create_dir_all(roaming.join("StrongDMM/config"))?;
            fs::write(
                roaming.join("StrongDMM/config/preferences.json"),
                r#"{"Version":3,"Interface":{"Scale":100,"Fps":60},"Application":{"CheckForUpdates":false,"AutoUpdate":false}}"#,
            )?;

            for offset in 0..2 {
                let index = (round + offset) % 2;
                let mut cmd = Command::new(&args[index]);
                if args[2] != "-" {
                    cmd.arg(std::path::absolute(&args[2])?);
                }
                cmd.stdout(std::process::Stdio::null())
                    .arg(std::path::absolute(&args[3])?)
                    .env("USERPROFILE", base)
                    .env("APPDATA", &roaming)
                    .env("LOCALAPPDATA", &local)
                    .env("HOWLING_DATA", &local)
                    .env("HOWLING_BENCH", "1");
                let start = Instant::now();
                let mut child = cmd.spawn()?;
                let mut p = Probe {
                    pid: child.id(),
                    window: std::ptr::null_mut(),
                    title: String::new(),
                };
                let mut sized = false;
                let mut rect = RECT::default();
                let mut ready = None;
                while start.elapsed() < Duration::from_secs(45) && child.try_wait()?.is_none() {
                    // SAFETY: the probe remains live during enumeration. Only resize the spawned window.
                    unsafe {
                        EnumWindows(Some(visit), &mut p as *mut Probe as LPARAM);
                        if !p.window.is_null() {
                            GetClientRect(p.window, &mut rect);
                            if IsIconic(p.window) != 0 {
                                ShowWindow(p.window, SW_SHOWNOACTIVATE);
                                sized = false;
                            } else if !sized && rect.right > 400 {
                                let mut bounds = RECT::default();
                                GetWindowRect(p.window, &mut bounds);
                                if IsZoomed(p.window) != 0 {
                                    ShowWindow(p.window, SW_RESTORE);
                                }
                                SetWindowPos(
                                    p.window,
                                    std::ptr::null_mut(),
                                    -4096,
                                    -4096,
                                    1920 + bounds.right - bounds.left - rect.right,
                                    1080 + bounds.bottom - bounds.top - rect.bottom,
                                    SWP_NOZORDER | SWP_NOACTIVATE,
                                );
                                sized = true;
                            }
                            if p.title.contains(name.as_ref())
                                && rect.right == 1920
                                && rect.bottom == 1080
                            {
                                ready = Some(start.elapsed());
                                break;
                            }
                        }
                    }
                    sleep(Duration::from_millis(10));
                }
                if let Some(duration) = ready {
                    sleep(Duration::from_secs(2));
                    let handle = child.as_raw_handle();
                    let before = stats(handle);
                    let idle = Instant::now();
                    sleep(Duration::from_secs(3));
                    let after = stats(handle);
                    let pct = (after.0 - before.0) as f64 / 100000. / idle.elapsed().as_secs_f64();
                    print!(
                        "{round},{},{},{},{},{},{pct:.2}",
                        ["HowlingDMM", "StrongDMM"][index],
                        duration.as_millis(),
                        rect.right,
                        rect.bottom,
                        after.1
                    );
                } else {
                    eprintln!("Timed out with title {:?}", p.title);
                }
                let closing = Instant::now();
                if child.try_wait()?.is_none() && !p.window.is_null() {
                    // SAFETY: verify process ownership again before closing.
                    unsafe {
                        let mut pid = 0;
                        GetWindowThreadProcessId(p.window, &mut pid);
                        if pid == child.id() {
                            PostMessageW(p.window, WM_CLOSE, 0, 0);
                        }
                    }
                }
                while closing.elapsed() < Duration::from_secs(5) {
                    if child.try_wait()?.is_some() {
                        break;
                    }
                    sleep(Duration::from_millis(2));
                }
                if child.try_wait()?.is_none() {
                    child.kill()?;
                    child.wait()?;
                    return Err("Failed to close test process".into());
                }
                if ready.is_none() {
                    return Err("No title marker".into());
                }
                println!(",{}", closing.elapsed().as_millis());
            }
        }
        Ok(())
    }
}

use super::*;
use std::time::{Duration, Instant};
pub(crate) struct Stress {
    start: Instant,
    prev: Instant,
    frames: usize,
    cycles: usize,
    dir: tempfile::TempDir,
    times: Vec<u64>,
    aggregate: Vec<u64>,
    verified: usize,
    limit: Duration,
    initial: Option<Stack>,
    baseline: Map,
    edited: Option<Stack>,
}
impl App {
    pub(crate) fn stress(&mut self, ctx: &egui::Context) {
        let Ok(limit) = std::env::var("HOWLING_STRESS") else {
            return;
        };
        if self.busy || self.tabs.is_empty() {
            return;
        }
        let now = Instant::now();
        let s = self.driver.stress.get_or_insert_with(|| Stress {
            start: now,
            prev: now,
            frames: 0,
            cycles: 0,
            dir: tempfile::tempdir().unwrap(),
            times: vec![],
            aggregate: vec![],
            verified: 0,
            limit: Duration::from_secs(limit.parse().unwrap()),
            initial: None,
            baseline: self.tabs[0].doc.snapshot().map,
            edited: None,
        });
        assert_eq!(s.cycles, s.verified, "cycle failed to reopen");
        if s.start.elapsed() >= s.limit && s.frames == 0 {
            if self.allow_close {
                return;
            }
            assert!(!s.aggregate.is_empty());
            s.aggregate.sort_unstable();
            let rank = |pct: usize| s.aggregate[(s.aggregate.len() * pct).div_ceil(100) - 1];
            eprintln!(
                "total_intervals={} us p50={} p95={} p99={} max={}",
                s.aggregate.len(),
                rank(50),
                rank(95),
                rank(99),
                rank(100)
            );
            eprintln!(
                "PASS stress seconds={} cycles={}",
                s.start.elapsed().as_secs(),
                s.cycles
            );
            self.allow_close = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if s.frames > 0 {
            s.times.push(s.prev.elapsed().as_micros() as u64);
        }
        s.prev = now;
        let t = &mut self.tabs[0];
        let size = t.doc.map().size();
        let center = Pos::new(size.x / 2, size.y / 2, 1 + (s.cycles as u32 % size.z));
        let phase = s.frames as f32 * 0.016;
        t.cam.z = center.z;
        t.cam.center = [
            center.x as f32 + phase.sin() * 64.,
            center.y as f32 + (phase * 1.7).cos() * 48.,
        ];
        t.cam.zoom = 15. + phase.sin() * 9.;
        match s.frames {
            10 => {
                let before = t.doc.map().get(center).unwrap().clone();
                s.initial = Some(before.clone());
                // After visiting each Z once, restore the original stack on the next pass.
                let original = s.baseline.get(center).unwrap();
                let after = if &before == original {
                    howling_tools::paint(&before, &Atom::new("/obj/structure/chair"), &t.doc.locks)
                } else {
                    original.clone()
                };
                s.edited = Some(after.clone());
                t.doc
                    .commit(t.doc.revision(), [(center, after)].into())
                    .unwrap();
                assert!(t.doc.dirty())
            }
            20 => {
                t.doc.undo().unwrap();
                assert_eq!(t.doc.map().get(center), s.initial.as_ref())
            }
            30 => {
                t.doc.redo().unwrap();
                assert!(t.doc.dirty());
                assert_eq!(t.doc.map().get(center), s.edited.as_ref())
            }
            _ => {}
        }
        s.frames += 1;
        if s.frames >= 1200 {
            s.aggregate.extend_from_slice(&s.times);
            s.times.sort_unstable();
            eprintln!(
                "elapsed={} cycles={} frame_us p50={} p95={} p99={} max={} size={:?}",
                s.start.elapsed().as_secs(),
                s.cycles,
                s.times[599],
                s.times[1139],
                s.times[1187],
                s.times.last().unwrap(),
                ctx.content_rect().size()
            );
            s.times.clear();
            s.frames = 0;
            s.cycles += 1;
            let path = s.dir.path().join(format!("cycle-{}.dmm", s.cycles % 2));
            let source = t.source.clone();
            let doc = t.doc.snapshot();
            let project = t.dme.clone();
            assert!(t.doc.dirty());
            let expected = s.edited.take().unwrap();
            t.doc.undo().unwrap();
            assert!(!t.doc.dirty());
            self.busy = true;
            self.job(ctx, move || {
                if path.exists() {
                    std::fs::remove_file(&path).unwrap()
                }
                let parsed = howling_persistence::save_copy(&path, &source, &doc.map).unwrap();
                assert_eq!(parsed.map.get(center), Some(&expected));
                let reopened = Tab::load(path, project).unwrap();
                assert!(reopened.doc.map().equivalent(&doc.map));
                Message::Checked(Box::new(reopened))
            });
        }
        ctx.request_repaint();
    }
}
impl Stress {
    pub(crate) fn verified(&mut self) {
        self.verified += 1;
    }
}

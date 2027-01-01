use super::Message;
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, mpsc};
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Watch(usize),
    Library,
    Prefab(usize),
    Previews,
    Mini,
    Task,
    Search,
    Icons,
    Palette,
    Variants,
    Sprites(usize),
}
struct Job {
    kind: Kind,
    run: Box<dyn FnOnce() -> Message + Send>,
}
#[derive(Default)]
struct Queue {
    jobs: VecDeque<Job>,
    stopped: bool,
}
#[derive(Default)]
struct Shared {
    queue: Mutex<Queue>,
    available: Condvar,
}
pub struct Pool(Arc<Shared>);
impl Pool {
    pub fn start(tx: mpsc::SyncSender<(bool, Message)>, ctx: eframe::egui::Context) -> Self {
        let shared = Arc::new(Shared::default());
        for _ in 0..3 {
            let state = shared.clone();
            let tx = tx.clone();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                loop {
                    let job = {
                        let mut q = state.queue.lock().unwrap();
                        while q.jobs.is_empty() && !q.stopped {
                            q = state.available.wait(q).unwrap()
                        }
                        if q.stopped {
                            return;
                        }
                        q.jobs.pop_front().unwrap()
                    };
                    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job.run))
                        .unwrap_or(Message::Panicked);
                    if tx.send((job.kind == Kind::Task, result)).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                }
            });
        }
        Self(shared)
    }
    pub fn submit(&self, kind: Kind, f: impl FnOnce() -> Message + Send + 'static) -> bool {
        let mut q = self.0.queue.lock().unwrap();
        if kind != Kind::Task {
            q.jobs.retain(|j| j.kind != kind)
        }
        if q.jobs.len() >= if kind == Kind::Task { 17 } else { 16 } {
            return false;
        }
        q.jobs.push_back(Job {
            kind,
            run: Box::new(f),
        });
        self.0.available.notify_one();
        true
    }
    pub fn close(&self, tab: usize) {
        let mut q = self.0.queue.lock().unwrap();
        q.jobs.retain(|j| {
            j.kind != Kind::Sprites(tab)
                && j.kind != Kind::Watch(tab)
                && j.kind != Kind::Prefab(tab)
        })
    }
}
impl Drop for Pool {
    fn drop(&mut self) {
        self.0.queue.lock().unwrap().stopped = true;
        self.0.available.notify_all()
    }
}

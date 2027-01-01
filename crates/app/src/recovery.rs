use howling_editor::Snapshot;
use howling_formats::Source;
use howling_persistence::journal::{self, Journal, Recovery};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
};
pub struct Request {
    pub started: std::time::Instant,
    pub tab: usize,
    pub path: PathBuf,
    pub source: Arc<Source>,
    pub snap: Snapshot,
    pub dirty: bool,
}
enum Event {
    Write(Request),
    Close(usize),
    Shutdown,
}
pub struct Writer {
    tx: mpsc::SyncSender<Event>,
    worker: Option<std::thread::JoinHandle<()>>,
    pub rx: mpsc::Receiver<(usize, u64, Result<(), howling_persistence::Error>)>,
}
fn root(path: &Path) -> std::io::Result<PathBuf> {
    journal::directory(
        &howling_persistence::settings::home()?.join("recovery"),
        path,
    )
}
pub fn pending(path: &Path, source: &Source) -> std::io::Result<Vec<Recovery>> {
    journal::discover_for(
        &howling_persistence::settings::home()?.join("recovery"),
        path,
        source,
    )
}
impl Writer {
    pub fn submit(&self, job: Request) -> bool {
        self.tx.try_send(Event::Write(job)).is_ok()
    }
    pub fn close(&self, id: usize) {
        let _ = self.tx.send(Event::Close(id));
    }
    pub fn shutdown(&mut self) {
        if let Some(handle) = self.worker.take() {
            let _ = self.tx.send(Event::Shutdown);
            let _ = handle.join();
        }
    }
    pub fn start(ctx: eframe::egui::Context) -> Self {
        let (tx, work) = mpsc::sync_channel::<Event>(8);
        let (done, rx) = mpsc::channel();
        let worker = std::thread::spawn(move || {
            let mut logs = HashMap::<usize, (PathBuf, Arc<Source>, Journal, u64)>::new();
            while let Ok(event) = work.recv() {
                let job = match event {
                    Event::Shutdown => break,
                    Event::Close(id) => {
                        logs.remove(&id);
                        continue;
                    }
                    Event::Write(job) => job,
                };
                let rev = job.snap.revision;
                let result = (|| -> Result<(), howling_persistence::Error> {
                    if !job.dirty {
                        if let Some((_, _, mut j, _)) = logs.remove(&job.tab) {
                            j.clean()?
                        }
                        return Ok(());
                    }
                    if let Some((path, source, j, last)) = logs.get_mut(&job.tab)
                        && *path == job.path
                        && Arc::ptr_eq(source, &job.source)
                    {
                        if *last != rev {
                            j.write(source, &job.snap.map, rev)?;
                            *last = rev;
                        }
                        return Ok(());
                    }
                    let mut j = Journal::new(root(&job.path)?);
                    j.write(&job.source, &job.snap.map, rev)?;
                    if let Some((_, _, mut old, _)) =
                        logs.insert(job.tab, (job.path, job.source, j, rev))
                    {
                        old.clean()?
                    }
                    Ok(())
                })();
                if cfg!(feature = "gui-test") && job.dirty && result.is_ok() {
                    eprintln!(
                        "journal rev={rev} durable_us={}",
                        job.started.elapsed().as_micros()
                    );
                }
                if done.send((job.tab, rev, result)).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
        Self {
            tx,
            rx,
            worker: Some(worker),
        }
    }
}
impl super::App {
    /// Always request an acknowledgement for the final dirty snapshot.
    /// Queued writes may still fail. The worker skips durable revisions.
    pub(super) fn finish_journals(&mut self) -> Vec<PathBuf> {
        if self.writer.worker.is_none() {
            return vec![];
        }
        let mut unconfirmed = HashMap::new();
        for t in &self.tabs {
            if t.doc.dirty() {
                unconfirmed.insert(t.journal_id, (t.doc.revision(), t.path.clone()));
            }
            if t.doc.dirty() || t.queued != Some(t.doc.revision()) {
                let _ = self.writer.tx.send(Event::Write(Request {
                    started: std::time::Instant::now(),
                    tab: t.journal_id,
                    path: t.path.clone(),
                    source: t.source.clone(),
                    snap: t.doc.snapshot(),
                    dirty: t.doc.dirty(),
                }));
            }
        }
        self.writer.shutdown();
        for (id, revision, result) in self.writer.rx.try_iter() {
            if result.is_ok()
                && unconfirmed
                    .get(&id)
                    .is_some_and(|(rev, _)| *rev == revision)
            {
                unconfirmed.remove(&id);
            }
        }
        unconfirmed.into_values().map(|(_, path)| path).collect()
    }
}
impl Drop for super::App {
    fn drop(&mut self) {
        self.finish_journals();
    }
}

use super::*;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
#[derive(Default)]
pub struct Progress {
    stage: AtomicUsize,
    count: AtomicUsize,
    cancel: AtomicBool,
}
impl Progress {
    pub fn state(&self) -> (usize, usize) {
        (self.stage.load(Relaxed), self.count.load(Relaxed))
    }
    pub fn cancel(&self) {
        self.cancel.store(true, Relaxed)
    }
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Relaxed)
    }
    pub fn edit(&self, n: usize) -> bool {
        self.stage.store(4, Relaxed);
        self.count.store(n, Relaxed);
        !self.cancelled()
    }
    pub(super) fn enter(&self, stage: usize) {
        self.count.store(0, Relaxed);
        self.stage.store(stage, Relaxed)
    }
    pub(super) fn tick(&self) -> bool {
        self.count.fetch_add(1, Relaxed);
        !self.cancelled()
    }
}
pub struct Project {
    pub env: Arc<Environment>,
    pub index: Arc<Index>,
    pub atlas: Atlas,
}
impl Project {
    pub fn build(
        path: Option<&std::path::Path>,
        map: &Map,
        progress: &Progress,
        cached: Option<Arc<Environment>>,
    ) -> std::io::Result<Self> {
        progress.enter(1);
        let env = match (path, cached) {
            (Some(p), Some(env)) if env.current(p, &|| progress.tick())? => env,
            (Some(p), _) => {
                progress.enter(1);
                Arc::new(Environment::read_with(p, &|| progress.tick())?)
            }
            (None, _) => Arc::new(Environment::default()),
        };
        progress.enter(2);
        let index = Arc::new(Index::build(&env, map));
        progress.enter(3);
        let atlas = Atlas::build_with(&env, map, &|| progress.tick())
            .ok_or(std::io::ErrorKind::Interrupted)?;
        Ok(Self { env, index, atlas })
    }
}

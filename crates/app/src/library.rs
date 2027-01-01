use super::*;
use howling_persistence::library;
pub fn read() -> Message {
    catalog(None)
}
pub(super) struct Item {
    pub name: String,
    pub size: Option<[u32; 2]>,
    pub image: Option<egui::ColorImage>,
}
fn catalog(created: Option<(usize, String, Room)>) -> Message {
    let names = match library::list() {
        Ok(v) => v,
        Err(e) => return Message::Failed(e.into()),
    }
    .into_iter()
    .map(|(name, data)| {
        let mut size = None;
        let image = (|| {
            let mut reader = png::Decoder::new(std::io::Cursor::new(data))
                .read_info()
                .ok()?;
            if reader.output_buffer_size() > 512 * 1024 {
                return None;
            }
            size = reader
                .info()
                .uncompressed_latin1_text
                .iter()
                .find(|t| t.keyword == "Tiles")
                .and_then(|t| {
                    let (x, y) = t.text.split_once('x')?;
                    Some([x.parse().ok()?, y.parse().ok()?])
                });
            let mut bytes = vec![0; reader.output_buffer_size()];
            let info = reader.next_frame(&mut bytes).ok()?;
            if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
                return None;
            }
            Some(egui::ColorImage::from_rgba_unmultiplied(
                [info.width as usize, info.height as usize],
                &bytes,
            ))
        })();
        Item { name, size, image }
    })
    .collect();
    Message::Library(names, created)
}
pub fn store(id: usize, name: String, room: Room, env: Arc<Environment>) -> Message {
    let result = (|| -> Result<(), diagnostics::Failure> {
        let map = room.map()?;
        let atlas = Atlas::build(&env, &map);
        let png = howling_renderer::thumbnail(&map, &atlas)?;
        library::store(&name, &map, &png)?;
        Ok(())
    })();
    match result {
        Ok(()) => catalog(Some((id, name, room))),
        Err(e) => Message::Failed(e),
    }
}
impl App {
    pub(super) fn select_prefab(&mut self, id: usize, name: String, room: Room) {
        if let Some(t) = self.tabs.get_mut(self.active).filter(|t| t.id == id) {
            let recent = &mut self.panels.library.recent;
            recent.retain(|n| n != &name);
            recent.insert(0, name.clone());
            recent.truncate(24);
            t.tool = Tool::Paste;
            t.gesture.cancel();
            t.prefab = Some((name, room));
            t.refresh_prefab();
            self.panels.inspector = Default::default();
            self.status.clear();
        }
    }
}
impl Tab {
    pub(super) fn refresh_prefab(&mut self) {
        self.prefab_request += 1;
        self.prefab_image = None;
        self.prefab_refresh = true;
    }
    pub(super) fn request_preview(&mut self, pool: &jobs::Pool, objects_only: bool) {
        if !self.prefab_refresh {
            return;
        }
        let Some((_, room)) = &self.prefab else {
            return;
        };
        let room = room.clone();
        let id = self.id;
        let seq = self.prefab_request;
        let env = self.env.clone();
        if pool.submit(jobs::Kind::Prefab(id), move || {
            let map = match room.map() {
                Ok(m) => m,
                Err(e) => return Message::Failed(e.into()),
            };
            let atlas = Atlas::build(&env, &map);
            let (size, bytes) = howling_renderer::thumbnail_pixels(&map, &atlas, objects_only);
            Message::PrefabImage(
                id,
                seq,
                egui::ColorImage::from_rgba_unmultiplied(size, &bytes),
            )
        }) {
            self.prefab_refresh = false;
        }
    }
}

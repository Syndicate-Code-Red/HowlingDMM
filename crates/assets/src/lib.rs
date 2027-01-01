use howling_core::*;
use howling_environment::Environment;
use howling_formats::dmi::Sheet;
use std::collections::HashMap;
#[derive(Clone, Debug)]
pub struct Sprite {
    pub directional: bool,
    pub animation: Option<std::sync::Arc<Animation>>,
    pub rect: [u32; 4],
    pub offset: [i32; 2],
    pub tint: [u8; 4],
    pub order: (i32, i32),
}
#[derive(Debug)]
pub struct Animation {
    pub frames: Vec<(u64, [u32; 4])>,
    pub period: u64,
}
impl Animation {
    pub fn at(&self, ms: u64) -> ([u32; 4], u64) {
        let time = ms % self.period;
        let i = self.frames.partition_point(|(end, _)| *end <= time);
        let (end, rect) = self.frames[i];
        (rect, end - time)
    }
}
pub const WIDTH: u32 = 4096;
pub struct Thumbnail {
    pub name: String,
    pub size: [usize; 2],
    pub rgba: Vec<u8>,
}
pub fn previews(env: &Environment, atoms: Vec<Atom>) -> Vec<(Atom, Thumbnail)> {
    let mut groups = HashMap::<String, Vec<Atom>>::new();
    for a in atoms {
        groups
            .entry(env.value(&a, "icon").unwrap_or("").into())
            .or_default()
            .push(a);
    }
    let mut out = vec![];
    for (path, atoms) in groups {
        let sheet = read_sheet(env, &path);
        for atom in atoms {
            let mut thumb = Thumbnail {
                name: atom.path.to_string(),
                size: [0, 0],
                rgba: vec![],
            };
            if let Some(s) = sheet.as_ref().filter(|s| s.width <= 256 && s.height <= 256) {
                let state = env.value(&atom, "icon_state").unwrap_or("");
                let dir = env
                    .value(&atom, "dir")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(2);
                let index = s.frame(state, dir, 0).unwrap_or(0);
                thumb.size = [s.width as usize, s.height as usize];
                thumb.rgba = s.rows(index).flatten().copied().collect();
            }
            out.push((atom, thumb))
        }
    }
    out
}
pub fn thumbnails(env: &Environment, atom: &Atom) -> Vec<Thumbnail> {
    let Some(sheet) = env.value(atom, "icon").and_then(|s| read_sheet(env, s)) else {
        return vec![];
    };
    let mut budget = 8 << 20;
    let mut out = vec![];
    for (name, state) in &sheet.states {
        let len = sheet.width as usize * sheet.height as usize * 4;
        if len > budget {
            break;
        }
        budget -= len;
        out.push(Thumbnail {
            name: name.clone(),
            size: [sheet.width as usize, sheet.height as usize],
            rgba: sheet.rows(state.start).flatten().copied().collect(),
        })
    }
    out
}
pub struct Loaded {
    groups: Vec<(String, Option<Sheet>, Vec<Atom>)>,
}
impl Loaded {
    pub fn fetch(env: &Environment, atoms: Vec<Atom>) -> Self {
        let mut groups = HashMap::<String, Vec<Atom>>::new();
        for atom in atoms {
            let path = env.value(&atom, "icon").unwrap_or("").to_string();
            groups.entry(path).or_default().push(atom);
        }
        Self {
            groups: groups
                .into_iter()
                .map(|(path, atoms)| {
                    let sheet = read_sheet(env, &path);
                    (path, sheet, atoms)
                })
                .collect(),
        }
    }
}
pub struct Atlas {
    pub overhang: f32,
    pub data: Vec<u8>,
    pub sprites: HashMap<Atom, Sprite>,
    pub errors: HashMap<Atom, String>,
    pub tile: u32,
    cursor: [u32; 3],
    frames: HashMap<(String, u32), [u32; 4]>,
}
impl Atlas {
    /// Match the visible texel and draw order, including overhanging sprites.
    pub fn hit(
        &self,
        map: &Map,
        p: Pos,
        world: [f32; 2],
        ms: u64,
        allowed: impl Fn(&Atom) -> bool,
    ) -> Option<(Pos, usize)> {
        let pad = (self.overhang.ceil() as u32).min(16);
        let mut order = None;
        let mut found = None;
        for y in (p.y.saturating_sub(pad).max(1)..=p.y.saturating_add(pad).min(map.size().y)).rev()
        {
            for x in p.x.saturating_sub(pad).max(1)..=p.x.saturating_add(pad).min(map.size().x) {
                let q = Pos::new(x, y, p.z);
                let Some(stack) = map.get(q) else { continue };
                for (i, a) in stack.iter().enumerate() {
                    if !allowed(a) {
                        continue;
                    }
                    let Some(sprite) = self.sprites.get(a) else {
                        continue;
                    };
                    if sprite.tint[3] == 0 || order.is_some_and(|o| o > sprite.order) {
                        continue;
                    }
                    let [u, v, w, h] = sprite
                        .animation
                        .as_ref()
                        .map_or(sprite.rect, |anim| anim.at(ms).0);
                    let px = ((world[0] - x as f32 + 1.) * self.tile as f32).floor() as i64
                        - sprite.offset[0] as i64;
                    let py = ((world[1] - y as f32 + 1.) * self.tile as f32).floor() as i64
                        - sprite.offset[1] as i64;
                    if px < 0 || py < 0 || px >= w as i64 || py >= h as i64 {
                        continue;
                    }
                    let at = ((v + h - 1 - py as u32) * WIDTH + u + px as u32) as usize * 4 + 3;
                    if self.data.get(at).is_some_and(|alpha| *alpha > 0) {
                        order = Some(sprite.order);
                        found = Some((q, i));
                    }
                }
            }
        }
        found
    }
    pub fn extend(&mut self, env: &Environment, loaded: Loaded) {
        for (path, sheet, atoms) in loaded.groups {
            for atom in atoms {
                self.insert(env, atom, &path, sheet.as_ref());
            }
        }
    }
    pub fn build(env: &Environment, map: &Map) -> Self {
        Self::build_with(env, map, &|| true).expect("uninterrupted build")
    }
    pub fn build_with(env: &Environment, map: &Map, progress: &dyn Fn() -> bool) -> Option<Self> {
        let mut atlas = Self {
            overhang: 1.,
            data: vec![0; WIDTH as usize * 4 * 64],
            sprites: HashMap::new(),
            errors: HashMap::new(),
            tile: env.tile(),
            cursor: [32, 0, 32],
            frames: HashMap::new(),
        };
        for y in 0..32 {
            for x in 0..32 {
                let i = (y * WIDTH as usize + x) * 4;
                let c = if x == y || x + y == 31 {
                    [255, 133, 91, 255]
                } else {
                    [74, 48, 67, 180]
                };
                atlas.data[i..i + 4].copy_from_slice(&c)
            }
        }
        let mut groups = HashMap::<String, Vec<Atom>>::new();
        let mut seen = std::collections::HashSet::new();
        for (_, stack) in map.stacks() {
            for atom in stack.iter() {
                if !seen.insert(atom) {
                    continue;
                }
                let icon = env.value(atom, "icon").unwrap_or("").to_string();
                groups.entry(icon).or_default().push(atom.clone())
            }
        }
        let mut groups = groups.into_iter().collect::<Vec<_>>();
        groups.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        for (path, atoms) in groups {
            if !progress() {
                return None;
            }
            let sheet = read_sheet(env, &path);
            for atom in atoms {
                atlas.insert(env, atom, &path, sheet.as_ref());
            }
        }
        Some(atlas)
    }
    pub fn add(&mut self, env: &Environment, atom: Atom) {
        let path = env.value(&atom, "icon").unwrap_or("").to_owned();
        self.insert(env, atom, &path, read_sheet(env, &path).as_ref())
    }
    fn pack(&mut self, path: &str, s: &Sheet, index: u32) -> Option<[u32; 4]> {
        let key = (path.to_owned(), index);
        if let Some(&rect) = self.frames.get(&key) {
            return Some(rect);
        }
        if s.width > WIDTH {
            return None;
        }
        let [mut x, mut y, mut h] = self.cursor;
        if x + s.width > WIDTH {
            x = 0;
            y += h;
            h = 0
        }
        if y + s.height > WIDTH {
            return None;
        }
        let len = (4 * WIDTH * (y + s.height)) as usize;
        if len > self.data.len() {
            self.data.resize(len, 0)
        }
        for (j, row) in s.rows(index).enumerate() {
            let i = 4 * ((y as usize + j) * WIDTH as usize + x as usize);
            self.data[i..i + row.len()].copy_from_slice(row)
        }
        self.cursor = [x + s.width, y, h.max(s.height)];
        let rect = [x, y, s.width, s.height];
        self.frames.insert(key, rect);
        Some(rect)
    }
    fn insert(&mut self, env: &Environment, atom: Atom, path: &str, sheet: Option<&Sheet>) {
        let val = |k| env.value(&atom, k).unwrap_or("");
        let dir = match val("dir") {
            "NORTH" => 1,
            "EAST" => 4,
            "WEST" => 8,
            "NORTHEAST" => 5,
            "SOUTHEAST" => 6,
            "NORTHWEST" => 9,
            "SOUTHWEST" => 10,
            v => v.parse().unwrap_or(2),
        };
        let name = val("icon_state");
        let frame = sheet.and_then(|s| s.frame(name, dir, 0));
        if frame.is_none() && atom.kind() != "area" {
            self.errors.insert(atom.clone(), format!("{path} [{name}]"));
        }
        let rect = sheet
            .and_then(|s| {
                self.pack(
                    path,
                    s,
                    frame
                        .or_else(|| {
                            env.alternate(&atom, "icon_state")
                                .and_then(|alt| s.frame(alt, dir, 0))
                        })
                        .or_else(|| s.frame("", dir, 0))
                        .unwrap_or(0),
                )
            })
            .unwrap_or([0, 0, 32, 32]);
        if sheet.is_some() && rect == [0, 0, 32, 32] {
            self.errors
                .insert(atom.clone(), format!("4096×4096 · {path} [{name}]"));
        }
        let animation = sheet.and_then(|s| {
            let state = s.states.get(name)?;
            if state.frames <= 1 {
                return None;
            }
            let mut frames = vec![];
            let mut period = 0;
            for i in 0..state.frames {
                let area = self.pack(path, s, s.frame(name, dir, i)?)?;
                let delay = state
                    .delay
                    .get(i as usize)
                    .copied()
                    .filter(|v| v.is_finite() && *v > 0.)
                    .unwrap_or(1.);
                period += (delay * 100.).clamp(10., 60000.) as u64;
                frames.push((period, area));
            }
            Some(std::sync::Arc::new(Animation { frames, period }))
        });
        let mut tint = [255; 4];
        let color = val("color").trim_start_matches('#');
        if matches!(color.len(), 6 | 8) && color.is_ascii() {
            for i in 0..3 {
                tint[i] = u8::from_str_radix(&color[i * 2..i * 2 + 2], 16).unwrap_or(255)
            }
        }
        let color_alpha = if color.len() == 8 && color.is_ascii() {
            u8::from_str_radix(&color[6..], 16).unwrap_or(255)
        } else {
            255
        };
        tint[3] = (u16::from(val("alpha").parse::<u8>().unwrap_or(255)) * u16::from(color_alpha)
            / 255) as u8;
        let layer = val("layer").parse::<f32>().unwrap_or(match atom.kind() {
            "turf" => 2.,
            "mob" => 4.,
            _ => 3.,
        });
        let order = if atom.kind() == "area" {
            // Mapping icons are overlays. Missing frames use the canvas colour instead.
            tint[3] = if frame.is_some() && rect != [0, 0, 32, 32] {
                90
            } else {
                0
            };
            (i32::MAX, i32::MAX)
        } else {
            (val("plane").parse().unwrap_or(0), (layer * 1000.) as i32)
        };
        let axis = |keys: [&'static str; 3]| {
            keys.into_iter()
                .fold(0i32, |n, k| n.saturating_add(val(k).parse().unwrap_or(0)))
        };
        let offset = [
            axis(["pixel_x", "pixel_w", "step_x"]),
            axis(["pixel_y", "pixel_z", "step_y"]),
        ];
        for i in 0..2 {
            self.overhang = self
                .overhang
                .max((offset[i].unsigned_abs() as f32 + rect[i + 2] as f32) / self.tile as f32)
        }
        let directional = sheet
            .and_then(|s| s.states.get(name))
            .is_some_and(|s| s.dirs > 1);
        self.sprites.insert(
            atom,
            Sprite {
                directional,
                animation,
                rect,
                order,
                offset,
                tint,
            },
        );
    }
    pub fn height(&self) -> u32 {
        self.data.len() as u32 / (4 * WIDTH)
    }
}
fn read_sheet(env: &Environment, path: &str) -> Option<Sheet> {
    let p = env.resource(path)?;
    if p.metadata().ok()?.len() > 64 << 20 {
        return None;
    }
    Sheet::decode(&std::fs::read(p).ok()?).ok()
}
#[test]
fn hit_respects_alpha_and_draw_order() {
    let p = Pos::new(1, 1, 1);
    let a = Atom::new("/obj/a");
    let b = Atom::new("/obj/b");
    let map = Map::new(p, Stack::from([a.clone(), b.clone()])).unwrap();
    let mut atlas = Atlas::build(&Environment::default(), &map);
    atlas.tile = 1;
    atlas.data[3] = 255;
    atlas.data[7] = 0;
    for (i, key) in [a, b].into_iter().enumerate() {
        atlas.sprites.insert(
            key,
            Sprite {
                rect: [i as u32, 0, 1, 1],
                offset: [0, 0],
                order: (0, i as i32),
                animation: None,
                tint: [255; 4],
                directional: false,
            },
        );
    }
    assert_eq!(atlas.hit(&map, p, [0.5, 0.5], 0, |_| true), Some((p, 0)));
    atlas.data[7] = 255;
    assert_eq!(atlas.hit(&map, p, [0.5, 0.5], 0, |_| true), Some((p, 1)));
    assert_eq!(
        atlas.hit(&map, p, [0.5, 0.5], 0, |a| a.path.as_ref() != "/obj/b"),
        Some((p, 0))
    );
}

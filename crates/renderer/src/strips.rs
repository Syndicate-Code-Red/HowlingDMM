//! Full-width visible strips keep the same tie order as a global stable sort.
//! A one-cell edit invalidates only its strip, including its preview.
use super::*;
use howling_assets::Animation;
use std::collections::BTreeMap;
use std::sync::Arc;
const HEIGHT: u32 = 16;
type Order = (i32, i32);
type Batch = (Order, std::ops::Range<u32>);
struct Strip {
    buffer: Buffer,
    ranges: Vec<Batch>,
    animations: Vec<(u64, Arc<Animation>, [u32; 4])>,
}
impl Strip {
    fn build(
        gpu: (&Device, &Queue),
        scene: (&Map, &Atlas),
        preview: &Preview<'_>,
        dim: bool,
        a: Pos,
        b: Pos,
    ) -> Self {
        let (map, atlas) = scene;
        let t = atlas.tile as f32;
        let mut groups = BTreeMap::<Order, Vec<(Instance, _)>>::new();
        for y in (a.y..=b.y).rev() {
            for x in a.x..=b.x {
                let p = Pos::new(x, y, a.z);
                let brush = preview
                    .brush
                    .as_ref()
                    .filter(|(pos, _)| *pos == p)
                    .map(|(_, s)| s);
                if let Some(stack) = preview.writes.get(&p).or(brush).or_else(|| map.get(p)) {
                    for atom in stack.iter() {
                        if preview.hidden.iter().any(|prefix| {
                            atom.path
                                .strip_prefix(prefix)
                                .is_some_and(|tail| tail.is_empty() || tail.starts_with('/'))
                        }) {
                            continue;
                        }
                        if let Some(s) = atlas.sprites.get(atom)
                            && s.tint[3] != 0
                            && !(dim && atom.kind() == "area")
                        {
                            let [u, v, w, h] = s.rect.map(|n| n as f32);
                            groups.entry(s.order).or_default().push((
                                Instance {
                                    bounds: [
                                        x as f32 - 1. + s.offset[0] as f32 / t,
                                        y as f32 - 1. + s.offset[1] as f32 / t,
                                        w / t,
                                        h / t,
                                    ],
                                    uv: [u, v, w, h],
                                    color: if dim {
                                        let [r, g, b, a] = s.tint;
                                        [r / 2, g / 2, b / 2, a]
                                    } else {
                                        s.tint
                                    },
                                },
                                s,
                            ));
                        }
                    }
                }
            }
        }
        let mut flat = Vec::new();
        let mut ranges = vec![];
        let mut animations = vec![];
        for (order, group) in groups {
            let start = flat.len() as u32;
            for (instance, s) in group {
                if let Some(anim) = &s.animation {
                    let offset = flat.len() * std::mem::size_of::<Instance>()
                        + std::mem::offset_of!(Instance, uv);
                    animations.push((offset as u64, anim.clone(), s.rect));
                }
                flat.push(instance)
            }
            ranges.push((order, start..flat.len() as u32))
        }
        let bytes = bytemuck::cast_slice(&flat);
        let buffer = buffer(gpu.0, bytes.len().max(4) as u64);
        if !bytes.is_empty() {
            gpu.1.write_buffer(&buffer, 0, bytes)
        }
        Self {
            buffer,
            ranges,
            animations,
        }
    }
}
#[derive(Default)]
pub(super) struct Cache {
    dim: bool,
    last: Option<(u64, Map)>,
    horizontal: Option<(u32, u32, u32)>,
    brush: Option<(Pos, Stack)>,
    hidden: Vec<String>,
    preview: BTreeMap<u32, Vec<(Pos, Stack)>>,
    strips: BTreeMap<u32, Strip>,
    order: Vec<(Order, u32, std::ops::Range<u32>)>,
}
fn strip(y: u32) -> u32 {
    (y - 1) / HEIGHT
}
impl Cache {
    pub(super) fn underlay() -> Self {
        Self {
            dim: true,
            ..Default::default()
        }
    }
    pub(super) fn buffer_bytes(&self) -> u64 {
        self.strips.values().map(|strip| strip.buffer.size()).sum()
    }
    pub(super) fn update(
        &mut self,
        gpu: (&Device, &Queue),
        scene: (&Map, &Atlas, u64),
        preview: Preview<'_>,
        a: Pos,
        b: Pos,
    ) {
        let (map, atlas, rev) = scene;
        let key = (a.x, b.x, a.z);
        let mut rebuild = false;
        if self.horizontal != Some(key) || self.hidden != preview.hidden {
            self.hidden = preview.hidden.to_vec();
            self.horizontal = Some(key);
            self.strips.clear();
            rebuild = true
        }
        if self.last.as_ref().is_none_or(|(r, _)| *r != rev) {
            if let Some((_, old)) = &self.last {
                if old.size() != map.size() {
                    self.strips.clear();
                    rebuild = true
                } else {
                    for (p, _) in old.differences(map) {
                        if p.z == a.z && p.x >= a.x && p.x <= b.x {
                            self.strips.remove(&strip(p.y));
                            rebuild = true
                        }
                    }
                }
            }
            self.last = Some((rev, map.clone()));
        }
        if self.brush != preview.brush {
            for (p, _) in self.brush.iter().chain(preview.brush.iter()) {
                self.strips.remove(&strip(p.y));
            }
            self.brush = preview.brush.clone();
            rebuild = true
        }
        let first = strip(a.y);
        let last = strip(b.y.max(1));
        let mut visible = BTreeMap::<u32, Vec<(Pos, Stack)>>::new();
        for (&p, s) in preview.writes {
            let k = strip(p.y);
            if p.z == a.z && (a.x..=b.x).contains(&p.x) && (first..=last).contains(&k) {
                visible.entry(k).or_default().push((p, s.clone()));
            }
        }
        for (&k, previous) in &self.preview {
            if visible.get(&k) != Some(previous) {
                self.strips.remove(&k);
                rebuild = true;
            }
        }
        for &k in visible.keys() {
            if !self.preview.contains_key(&k) {
                self.strips.remove(&k);
                rebuild = true;
            }
        }
        self.preview = visible;
        let old = self.strips.len();
        self.strips.retain(|&k, _| k >= first && k <= last);
        rebuild |= old != self.strips.len();
        for k in first..=last {
            self.strips.entry(k).or_insert_with(|| {
                rebuild = true;
                Strip::build(
                    gpu,
                    (map, atlas),
                    &preview,
                    self.dim,
                    Pos::new(a.x, k * HEIGHT + 1, a.z),
                    Pos::new(b.x, ((k + 1) * HEIGHT).min(map.size().y), a.z),
                )
            });
        }
        if rebuild {
            self.order.clear();
            for (&k, strip) in self.strips.iter().rev() {
                for (order, range) in &strip.ranges {
                    self.order.push((*order, k, range.clone()))
                }
            }
            self.order.sort_by_key(|v| v.0)
        }
    }
    pub(super) fn animate(&mut self, queue: &Queue, ms: u64) -> Option<std::time::Duration> {
        let mut next = u64::MAX;
        for strip in self.strips.values_mut() {
            for (offset, anim, current) in &mut strip.animations {
                let (frame, delay) = anim.at(ms);
                next = next.min(delay);
                if *current != frame {
                    queue.write_buffer(
                        &strip.buffer,
                        *offset,
                        bytemuck::cast_slice(&frame.map(|v| v as f32)),
                    );
                    *current = frame
                }
            }
        }
        (next != u64::MAX).then(|| std::time::Duration::from_millis(next))
    }
    pub(super) fn draw(&self, pass: &mut RenderPass<'_>) {
        for (_, k, range) in &self.order {
            pass.set_vertex_buffer(0, self.strips[k].buffer.slice(..));
            pass.draw(0..6, range.clone())
        }
    }
}

use super::*;
use std::hash::{DefaultHasher, Hash, Hasher};

pub fn zone(path: &str) -> Color32 {
    let mut h = DefaultHasher::new();
    path.hash(&mut h);
    let c = h.finish().to_le_bytes();
    Color32::from_rgb(90 + c[0] % 166, 90 + c[1] % 166, 90 + c[2] % 166)
}

pub fn badge(painter: &egui::Painter, anchor: egui::Pos2, text: String, color: Color32) {
    let clip = painter.clip_rect().shrink(4.);
    let galley = painter.layout(
        text,
        egui::FontId::proportional(14.),
        color,
        (clip.width() - 20.).clamp(60., 395.),
    );
    let size = galley.size() + egui::vec2(18., 10.);
    let mut origin = anchor;
    if origin.y + size.y > clip.bottom() {
        origin.y -= size.y + 42.;
    }
    origin = origin.min(clip.max - size).max(clip.min);
    let bounds = egui::Rect::from_min_size(origin, size);
    painter.rect_filled(bounds, 5., Color32::from_rgb(12, 17, 26));
    painter.rect_stroke(bounds, 5., Stroke::new(1_f32, color), StrokeKind::Inside);
    painter.galley(origin + egui::vec2(9., 5.), galley, color);
}

/// Batch continuous horizontal spans. Never construct widgets per tile.
pub fn draw(
    painter: &egui::Painter,
    cam: &Camera,
    map: &Map,
    hidden: &[String],
    layout: &howling_ui::Layout,
    cell: impl Fn(Pos) -> egui::Rect,
) {
    let areas = !hidden.iter().any(|k| k == "/area");
    let mark = layout.mark_hidden && !hidden.is_empty();
    let borders = areas && layout.borders && cam.zoom >= 3.;
    let visible_area = |a: &&Atom| {
        a.kind() == "area"
            && !hidden.iter().any(|group| {
                a.path
                    .strip_prefix(group)
                    .is_some_and(|tail| tail.is_empty() || tail.starts_with('/'))
            })
    };
    if !areas && !mark && !borders {
        return;
    }
    let half = painter.clip_rect().size() * 0.5;
    let [x0, y0] = cam.world([-half.x, half.y]);
    let [x1, y1] = cam.world([half.x, -half.y]);
    let size = map.size();
    let left = x0.floor() as u32;
    let right = (x1.ceil() as u32).min(size.x);
    if left >= right {
        return;
    }
    for y in (y0.floor() as u32).saturating_add(1)..=(y1.ceil() as u32).min(size.y) {
        let mut start = left + 1;
        let mut last = (None, false);
        for x in left + 1..=right + 1 {
            let stack = if x > right {
                None
            } else {
                map.get(Pos::new(x, y, cam.z))
            };
            let area = stack
                .filter(|_| areas)
                .and_then(|s| s.iter().find(visible_area))
                .map(|a| a.path.as_ref());
            if borders && x <= right {
                let zone_at = |x, y| {
                    map.get(Pos::new(x, y, cam.z))
                        .and_then(|s| s.iter().find(visible_area))
                        .map(|a| a.path.as_ref())
                };
                let current = area;
                let r = cell(Pos::new(x, y, cam.z));
                let pen = Stroke::new(2.2_f32, Color32::from_rgb(255, 205, 102));
                if x > 1
                    && current
                        != if x == left + 1 {
                            zone_at(x - 1, y)
                        } else {
                            last.0
                        }
                {
                    painter.line_segment([r.left_top(), r.left_bottom()], pen);
                }
                if y > 1 && current != zone_at(x, y - 1) {
                    painter.line_segment([r.left_bottom(), r.right_bottom()], pen);
                }
            }
            let masked = mark
                && stack.is_some_and(|s| {
                    s.iter().any(|a| {
                        hidden.iter().any(|group| {
                            a.path
                                .strip_prefix(group)
                                .is_some_and(|tail| tail.is_empty() || tail.starts_with('/'))
                        })
                    })
                });
            if (area, masked) != last {
                if x > start {
                    let bounds =
                        cell(Pos::new(start, y, cam.z)).union(cell(Pos::new(x - 1, y, cam.z)));
                    if let Some(path) = last.0 {
                        painter.rect_filled(
                            bounds,
                            0.,
                            zone(path).gamma_multiply(if cam.zoom < 10. { 0.45 } else { 0.19 }),
                        );
                    }
                    if last.1 {
                        let stroke = Stroke::new(1.7_f32, Color32::from_rgb(248, 156, 97));
                        painter.rect_stroke(bounds, 0., stroke, StrokeKind::Inside);
                        if cam.zoom >= 8. {
                            for n in start..x {
                                let b = cell(Pos::new(n, y, cam.z));
                                painter.line_segment([b.left_bottom(), b.right_top()], stroke);
                            }
                        }
                    }
                }
                last = (area, masked);
                start = x;
            }
        }
    }
}
/// Group adjacent matches once, away from the render loop. The canvas only
/// visits visible rows and draws one outline for each contiguous span.
#[derive(Default)]
pub struct Highlights(Vec<(Pos, Pos)>);
impl Highlights {
    pub fn build(points: impl Iterator<Item = Pos>) -> Self {
        let mut points = points.collect::<Vec<_>>();
        points.sort_unstable_by_key(|p| (p.z, p.y, p.x));
        let mut bands = Vec::<(Pos, Pos)>::new();
        for p in points {
            if let Some((_, end)) = bands.last_mut()
                && (p.z, p.y) == (end.z, end.y)
                && p.x <= end.x.saturating_add(1)
            {
                *end = p;
            } else {
                bands.push((p, p));
            }
        }
        Self(bands)
    }
    pub fn clear(&mut self) {
        self.0.clear();
    }
    pub fn visible(&self, cam: Camera, half: egui::Vec2) -> impl Iterator<Item = (Pos, Pos)> + '_ {
        let [left, bottom] = cam.world([-half.x, half.y]);
        let [right, top] = cam.world([half.x, -half.y]);
        let first = self
            .0
            .partition_point(|(p, _)| (p.z, p.y) <= (cam.z, bottom.floor() as u32));
        self.0[first..]
            .iter()
            .copied()
            .take_while(move |(p, _)| p.z == cam.z && p.y <= top.ceil() as u32)
            .filter(move |(p, q)| q.x as f32 > left && p.x <= right.ceil() as u32)
    }
}
#[test]
fn visible_bands_skip_other_levels_and_duplicate_objects() {
    let pos = |x, y| Pos::new(x, y, 2);
    let list = Highlights::build(
        [
            pos(3, 3),
            pos(2, 3),
            pos(2, 3),
            pos(5, 3),
            pos(1, 1),
            pos(2, 5),
            Pos::new(2, 3, 1),
            Pos::new(2, 3, 3),
        ]
        .into_iter(),
    );
    let cam = Camera {
        center: [2., 2.],
        zoom: 10.,
        z: 2,
    };
    assert_eq!(
        list.visible(cam, egui::vec2(10., 10.)).collect::<Vec<_>>(),
        [(pos(2, 3), pos(3, 3))]
    );
}

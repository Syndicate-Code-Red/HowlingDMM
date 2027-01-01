use super::*;
use std::io::{self, Write};
/// Levels are stacked vertically, ascending Z. Tile origins are lower left.
pub fn export_png(
    writer: impl Write,
    map: &Map,
    atlas: &Atlas,
    min: Pos,
    max: Pos,
    hidden: &[String],
) -> io::Result<()> {
    export_with(writer, map, atlas, min, max, hidden, || true)
}
pub fn export_with(
    writer: impl Write,
    map: &Map,
    atlas: &Atlas,
    min: Pos,
    max: Pos,
    hidden: &[String],
    tick: impl Fn() -> bool,
) -> io::Result<()> {
    if !map.size().contains(max) || !max.contains(min) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let tile = atlas.tile;
    let w = (max.x - min.x + 1)
        .checked_mul(tile)
        .ok_or(io::ErrorKind::InvalidInput)?;
    let level_h = (max.y - min.y + 1)
        .checked_mul(tile)
        .ok_or(io::ErrorKind::InvalidInput)?;
    let h = (max.z - min.z + 1)
        .checked_mul(level_h)
        .ok_or(io::ErrorKind::InvalidInput)?;
    if w as u64 * level_h as u64 > 134217728 {
        return Err(io::ErrorKind::OutOfMemory.into());
    }
    let mut encoder = png::Encoder::new(writer, w, h);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    let mut output = encoder.write_header()?;
    let mut stream = output.stream_writer_with_size(65536)?;
    let mut rgba = vec![0; 4 * w as usize * level_h as usize];
    for z in min.z..=max.z {
        rgba.fill(0);
        let mut list = vec![];
        for y in (min.y..=max.y).rev() {
            if !tick() {
                return Err(io::ErrorKind::Interrupted.into());
            }
            for x in min.x..=max.x {
                if let Some(stack) = map.get(Pos::new(x, y, z)) {
                    for atom in stack.iter() {
                        if atom.kind() == "area"
                            || hidden.iter().any(|k| {
                                atom.path
                                    .strip_prefix(k)
                                    .is_some_and(|s| s.is_empty() || s.starts_with('/'))
                            })
                        {
                            continue;
                        }
                        if let Some(sprite) = atlas.sprites.get(atom) {
                            list.push((sprite, (x - min.x) * tile, (max.y - y + 1) * tile));
                        }
                    }
                }
            }
        }
        list.sort_by_key(|(s, _, _)| s.order);
        for (n, (s, x, y)) in list.into_iter().enumerate() {
            if n.is_multiple_of(512) && !tick() {
                return Err(io::ErrorKind::Interrupted.into());
            }
            let [u, v, width, height] = s.rect;
            let left = x as i64 + s.offset[0] as i64;
            let top = y as i64 - height as i64 - s.offset[1] as i64;
            for j in 0..height {
                let ty = top + j as i64;
                if ty < 0 || ty >= level_h as i64 {
                    continue;
                }
                for i in 0..width {
                    let tx = left + i as i64;
                    if tx < 0 || tx >= w as i64 {
                        continue;
                    }
                    let src = 4 * ((v + j) * WIDTH + u + i) as usize;
                    let dst = 4 * (ty as usize * w as usize + tx as usize);
                    blend(&mut rgba[dst..dst + 4], &atlas.data[src..src + 4], s.tint);
                }
            }
        }
        for block in rgba.chunks(256 * 1024) {
            if !tick() {
                return Err(io::ErrorKind::Interrupted.into());
            }
            stream.write_all(block)?;
        }
    }
    stream.finish()?;
    output.finish()?;
    Ok(())
}
/// Downsample directly into a small image, including the entire first level.
/// A station-sized prefab must never require a station-sized RGBA buffer.
pub fn thumbnail(map: &Map, atlas: &Atlas) -> io::Result<Vec<u8>> {
    let size = map.size();
    let ([width, height], buffer) = thumbnail_pixels(map, atlas, false);
    let mut bytes = Vec::new();
    {
        let mut png = png::Encoder::new(&mut bytes, width as u32, height as u32);
        png.set_color(png::ColorType::Rgba);
        png.set_depth(png::BitDepth::Eight);
        png.add_text_chunk("Tiles".into(), format!("{}x{}", size.x, size.y))?;
        png.write_header()?.write_image_data(&buffer)?;
    }
    Ok(bytes)
}
pub fn thumbnail_pixels(map: &Map, atlas: &Atlas, objects_only: bool) -> ([usize; 2], Vec<u8>) {
    let size = map.size();
    let tile = i64::from(atlas.tile);
    let w = i64::from(size.x) * tile;
    let h = i64::from(size.y) * tile;
    let step = (w.max(h) + 239) / 240;
    let width = (w + step - 1) / step;
    let height = (h + step - 1) / step;
    let mut buffer = vec![0; (width * height * 4) as usize];
    let mut sprites = Vec::new();
    for y in (1..=size.y).rev() {
        for x in 1..=size.x {
            if let Some(stack) = map.get(Pos::new(x, y, 1)) {
                for atom in stack.iter() {
                    if atom.kind() == "area"
                        || objects_only && !matches!(atom.kind(), "mob" | "obj")
                    {
                        continue;
                    }
                    if let Some(s) = atlas.sprites.get(atom) {
                        sprites.push((
                            s,
                            i64::from(x - 1) * tile,
                            i64::from(size.y - y + 1) * tile,
                        ));
                    }
                }
            }
        }
    }
    sprites.sort_by_key(|(s, _, _)| s.order);
    for (s, x, y) in sprites {
        let [u, v, sw, sh] = s.rect.map(i64::from);
        let left = x + i64::from(s.offset[0]);
        let top = y - sh - i64::from(s.offset[1]);
        for dy in (top / step).max(0)..((top + sh + step - 1) / step).min(height) {
            let j = (dy * step + step / 2).min(h - 1) - top;
            if !(0..sh).contains(&j) {
                continue;
            }
            for dx in (left / step).max(0)..((left + sw + step - 1) / step).min(width) {
                let i = (dx * step + step / 2).min(w - 1) - left;
                if !(0..sw).contains(&i) {
                    continue;
                }
                let src = (4 * ((v + j) * i64::from(WIDTH) + u + i)) as usize;
                let dst = (4 * (dy * width + dx)) as usize;
                blend(&mut buffer[dst..dst + 4], &atlas.data[src..src + 4], s.tint);
            }
        }
    }
    ([width as usize, height as usize], buffer)
}
fn blend(dst: &mut [u8], src: &[u8], tint: [u8; 4]) {
    let alpha = src[3] as u32 * tint[3] as u32 / 255;
    if alpha == 0 {
        return;
    }
    let back = dst[3] as u32 * (255 - alpha) / 255;
    for i in 0..3 {
        let value = src[i] as u32 * tint[i] as u32 / 255;
        dst[i] = ((value * alpha + dst[i] as u32 * back) / (alpha + back)) as u8;
    }
    dst[3] = (alpha + back) as u8;
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn alpha_order() {
        let mut dst = [0, 0, 255, 255];
        blend(&mut dst, &[255, 0, 0, 128], [255; 4]);
        assert_eq!(dst, [128, 0, 127, 255]);
        blend(&mut dst, &[25, 25, 25, 255], [255, 0, 255, 255]);
        assert_eq!(dst, [25, 0, 25, 255]);
    }
    #[test]
    fn anchored_zoom() {
        let mut c = Camera {
            center: [40., 22.],
            zoom: 16.,
            z: 2,
        };
        let p = [42., -32.];
        let old = c.world(p);
        c.zoom_at(p, 1.5);
        for (a, b) in c.world(p).into_iter().zip(old) {
            assert!((a - b).abs() < 0.0001)
        }
        assert_eq!(c.pick(p, Pos::new(50, 30, 2)), Some(Pos::new(43, 25, 2)));
    }
}

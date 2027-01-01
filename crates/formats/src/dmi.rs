use std::{
    collections::BTreeMap,
    io::{self, Cursor},
};
#[derive(Debug)]
pub struct State {
    pub start: u32,
    pub dirs: u32,
    pub frames: u32,
    pub delay: Vec<f32>,
}
pub struct Sheet {
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub rgba: Vec<u8>,
    pub states: BTreeMap<String, State>,
}
impl Sheet {
    pub fn decode(bytes: &[u8]) -> io::Result<Self> {
        let err = || io::Error::new(io::ErrorKind::InvalidData, "DMI");
        let mut decoder = png::Decoder::new(Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info()?;
        if reader.output_buffer_size() > 128 << 20
            || u64::from(reader.info().width) * u64::from(reader.info().height) > (128 << 20) / 4
        {
            return Err(err());
        }
        let mut data = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut data)?;
        let meta = reader.info();
        let text = meta
            .compressed_latin1_text
            .iter()
            .find(|t| t.keyword == "Description")
            .and_then(|t| t.get_text().ok())
            .or_else(|| {
                meta.uncompressed_latin1_text
                    .iter()
                    .find(|t| t.keyword == "Description")
                    .map(|t| t.text.clone())
            })
            .unwrap_or_default();
        let mut width = info.width;
        let mut height = info.height;
        let mut items: Vec<(String, State)> = vec![];
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let v = v.trim();
            let n = || v.parse::<u32>().ok().filter(|v| *v > 0).ok_or_else(err);
            match k.trim() {
                "width" => width = n()?,
                "height" => height = n()?,
                "state" => items.push((
                    v.trim_matches('"').into(),
                    State {
                        start: 0,
                        dirs: 1,
                        frames: 1,
                        delay: vec![],
                    },
                )),
                "frames" => items.last_mut().ok_or_else(err)?.1.frames = n()?,
                "dirs" => {
                    let dirs = n()?;
                    if !matches!(dirs, 1 | 4 | 8) {
                        return Err(err());
                    }
                    items.last_mut().ok_or_else(err)?.1.dirs = dirs;
                }
                "delay" => {
                    items.last_mut().ok_or_else(err)?.1.delay =
                        v.split(',').filter_map(|s| s.trim().parse().ok()).collect()
                }
                _ => {}
            }
        }
        if items.is_empty() {
            items.push((
                String::new(),
                State {
                    start: 0,
                    dirs: 1,
                    frames: 1,
                    delay: vec![],
                },
            ))
        }
        let mut states = BTreeMap::new();
        let mut offset = 0u32;
        for (key, mut st) in items {
            st.start = offset;
            offset = offset
                .checked_add(st.dirs.checked_mul(st.frames).ok_or_else(err)?)
                .ok_or_else(err)?;
            states.entry(key).or_insert(st);
        }
        if offset > (info.width / width) * (info.height / height) {
            return Err(err());
        }
        let rgba = match info.color_type {
            png::ColorType::Rgba => data,
            png::ColorType::Rgb => data
                .as_chunks::<3>()
                .0
                .iter()
                .flat_map(|v| [v[0], v[1], v[2], 255])
                .collect(),
            png::ColorType::Grayscale => data.iter().flat_map(|&v| [v, v, v, 255]).collect(),
            png::ColorType::GrayscaleAlpha => data
                .as_chunks::<2>()
                .0
                .iter()
                .flat_map(|v| [v[0], v[0], v[0], v[1]])
                .collect(),
            _ => return Err(err()),
        };
        Ok(Self {
            width,
            height,
            stride: info.width,
            rgba,
            states,
        })
    }
    pub fn frame(&self, name: &str, dir: u32, frame: u32) -> Option<u32> {
        let s = self.states.get(name)?;
        let index = [2, 1, 4, 8, 6, 10, 5, 9]
            .iter()
            .position(|v| *v == dir)
            .unwrap_or_default() as u32;
        Some(s.start + (frame % s.frames) * s.dirs + index % s.dirs)
    }
    pub fn rows(&self, index: u32) -> impl Iterator<Item = &[u8]> {
        let cols = self.stride / self.width;
        let rows = self.rgba.len() / 4 / self.stride as usize / self.height as usize;
        let valid = (index / cols) < rows as u32;
        let first = if valid {
            index / cols * self.height * self.stride + index % cols * self.width
        } else {
            0
        };
        (0..if valid { self.height } else { 0 }).map(move |y| {
            let i = ((first + y * self.stride) * 4) as usize;
            &self.rgba[i..i + 4 * self.width as usize]
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sheet(description: &str) -> io::Result<Sheet> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, 4, 2);
        encoder.add_text_chunk("Description".into(), description.into())?;
        encoder.write_header()?.write_image_data(&[0; 8])?;
        Sheet::decode(&bytes)
    }
    #[test]
    fn directions_frames_and_invalid_data() {
        let base = "width=1\nheight=1\nstate=\"idle\"\ndirs=4\n";
        let dmi = sheet(&format!("{base}frames=2\ndelay=2,3")).unwrap();
        assert_eq!(dmi.frame("idle", 8, 1), Some(7));
        assert_eq!(dmi.frame("idle", 2, 2), Some(0));
        assert_eq!(dmi.states["idle"].delay, [2., 3.]);
        assert_eq!(dmi.rows(7).count(), 1);
        assert_eq!(dmi.rows(u32::MAX).count(), 0);
        for bad in [
            "width=0",
            "dirs=3",
            "height=3",
            "frames=3",
            "dirs=4294967295\nframes=4",
        ] {
            assert!(sheet(&format!("{base}{bad}")).is_err());
        }
    }
}

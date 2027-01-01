use howling_core::*;
use std::collections::HashMap;
pub struct Mini {
    pub size: [usize; 2],
    pub rgb: Vec<u8>,
}
impl Mini {
    pub fn build(map: &Map, z: u32) -> Self {
        let size = map.size();
        let stride = size.x.max(size.y).div_ceil(480);
        let w = size.x.div_ceil(stride);
        let h = size.y.div_ceil(stride);
        let colors = map
            .stacks()
            .map(|(id, stack)| {
                let color = if stack.iter().any(|a| a.kind() == "mob") {
                    [242, 145, 92]
                } else if stack.iter().any(|a| a.path.contains("door")) {
                    [87, 213, 181]
                } else if stack.iter().any(|a| {
                    a.kind() == "turf"
                        && (a.path.contains("wall")
                            || a.path.contains("closed")
                            || a.path.contains("bulkhead"))
                }) {
                    [161, 178, 196]
                } else if stack.iter().any(|a| a.kind() == "obj") {
                    [108, 138, 159]
                } else if stack
                    .iter()
                    .any(|a| a.kind() == "turf" && a.path.contains("space"))
                {
                    [12, 17, 27]
                } else {
                    [59, 76, 92]
                };
                (id, color)
            })
            .collect::<HashMap<_, _>>();
        let mut rgb = Vec::with_capacity((w * h * 3) as usize);
        for y in (0..h).rev() {
            for x in 0..w {
                let p = Pos::new(x * stride + 1, y * stride + 1, z);
                rgb.extend_from_slice(map.id(p).and_then(|id| colors.get(&id)).unwrap_or(&[0; 3]));
            }
        }
        Self {
            size: [w as usize, h as usize],
            rgb,
        }
    }
}

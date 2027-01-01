//! Generate the original, distributable Relay example.
use howling_core::*;
use std::{fs::File, path::Path, sync::Arc};
const N: usize = 9;
struct Art {
    bytes: Vec<u8>,
    tile: usize,
}
impl Art {
    fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, c: u32) {
        assert!(x + w <= 32 && y + h <= 32);
        for j in y..y + h {
            for i in x..x + w {
                let off = 4 * (j * 32 * N + self.tile * 32 + i);
                self.bytes[off..off + 4].copy_from_slice(&((c << 8) | 255).to_be_bytes());
            }
        }
    }
    fn plate(&mut self, x: usize, y: usize, w: usize, h: usize, c: u32) {
        self.rect(x, y, w, h, 0x151d2b);
        self.rect(x + 1, y + 1, w - 2, h - 3, c);
        self.rect(x + 2, y + 1, w - 4, 1, 0xabbccc);
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo");
    let mut art = Art {
        bytes: vec![0; 32 * 32 * N * 4],
        tile: 0,
    };
    for n in 0..2 {
        art.tile = n;
        art.rect(0, 0, 32, 32, 0x263344);
        art.rect(1, 1, 31, 31, 0x455462);
        art.rect(1, 1, 31, 1, 0x536571);
        art.rect(2, 2, 28, 28, 0x3e4c5b);
        for x in [3, 27] {
            for y in [3, 27] {
                art.rect(x, y, 2, 2, 0x2a3749)
            }
        }
        if n == 1 {
            for y in [10, 19] {
                art.rect(0, y, 32, 3, 0x27858a);
                art.rect(0, y, 32, 1, 0x51d5c6)
            }
        }
    }
    art.tile = 2;
    art.rect(0, 0, 32, 32, 0x151b29);
    art.plate(0, 2, 32, 28, 0x344256);
    art.plate(1, 1, 30, 19, 0x68788a);
    art.rect(3, 4, 26, 10, 0x55647a);
    for x in [3, 7, 23, 27] {
        art.rect(x, 21, 2, 5, 0x1b2532)
    }
    art.rect(12, 21, 8, 2, 0x40ceb1);
    art.tile = 3;
    art.plate(1, 3, 30, 27, 0x243445);
    art.plate(3, 2, 26, 16, 0x114552);
    for (i, h) in [4, 7, 2, 5, 8, 6, 3, 2, 5].into_iter().enumerate() {
        art.rect(6 + i * 2, 13 - h, 1, h, 0x59e5ca)
    }
    art.rect(4, 17, 24, 7, 0x667587);
    art.rect(6, 19, 13, 3, 0x26364b);
    art.rect(22, 19, 3, 2, 0xf6ad53);
    art.tile = 4;
    art.plate(9, 8, 14, 22, 0x344458);
    art.plate(5, 9, 22, 16, 0xa45139);
    art.plate(5, 4, 22, 11, 0xd58455);
    art.rect(8, 7, 16, 3, 0xf9b675);
    for x in [4, 24] {
        art.plate(x, 12, 5, 10, 0x61463e)
    }
    art.tile = 5;
    art.plate(7, 14, 18, 16, 0xb37459);
    art.plate(5, 13, 22, 7, 0xcf9259);
    for (x, y, c) in [
        (3, 6, 0x2e7963),
        (19, 5, 0x28684c),
        (12, 1, 0x54a667),
        (8, 9, 0x58ab65),
        (15, 12, 0x78b951),
        (1, 14, 0x3f9259),
        (21, 13, 0x3d8e56),
    ] {
        art.rect(x + 1, y, 8, 8, 0x184b3f);
        art.rect(x, y + 1, 10, 5, c);
        art.rect(x + 2, y, 6, 2, 0x88c873)
    }
    art.tile = 6;
    art.plate(2, 4, 28, 26, 0x76513b);
    art.plate(2, 3, 28, 17, 0xb57d45);
    art.rect(6, 6, 20, 10, 0x8e613b);
    for x in [7, 21] {
        art.rect(x, 3, 3, 24, 0x283140);
        art.rect(x, 3, 1, 22, 0x526372)
    }
    art.rect(11, 19, 9, 4, 0xfcc46a);
    for n in 7..9 {
        art.tile = n;
        art.plate(7, 8, 18, 17, 0x304353);
        art.rect(10, 11, 12, 9, if n == 7 { 0x3efad2 } else { 0x249779 });
        art.rect(12, 12, 8, 3, 0xb7ffe1);
    }
    let mut desc = "# BEGIN DMI\nversion = 4.0\n\twidth = 32\n\theight = 32\n".to_owned();
    for name in [
        "deck", "stripe", "wall", "terminal", "seat", "plant", "case", "beacon",
    ] {
        desc.push_str(&format!("state = \"{name}\"\n\tdirs = 1\n"));
        desc.push_str(if name == "beacon" {
            "\tframes = 2\n\tdelay = 4,8\n"
        } else {
            "\tframes = 1\n"
        })
    }
    desc.push_str("# END DMI\n");
    let mut enc = png::Encoder::new(File::create(dir.join("relay.dmi"))?, 32 * N as u32, 32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.add_ztxt_chunk("Description".into(), desc)?;
    enc.write_header()?.write_image_data(&art.bytes)?;
    let size = Pos::new(23, 15, 2);
    let mut map = Map::new(size, Arc::default())?;
    for p in size.positions() {
        let Pos { x, y, z } = p;
        let wall = x == 1
            || x == 23
            || y == 1
            || y == 15
            || ((x == 8 || x == 16) && !(6..=9).contains(&y))
            || ((y == 6 || y == 10) && x != 4 && x != 20 && !(8..=16).contains(&x));
        let garden = (x < 8 && y > 10) || (z == 2 && x > 16 && y < 6);
        let mut stack = vec![];
        if !wall {
            let obj = if garden && x % 2 == 1 && y % 2 == 1 {
                Some("plant")
            } else if (y == 13 || y == 3) && (10..=14).contains(&x) && x % 2 == 0 {
                Some("terminal")
            } else if (y == 12 || y == 4) && (10..=14).contains(&x) && x % 2 == 0 {
                Some("seat")
            } else if (x == 7 || x == 17) && (y == 7 || y == 9) {
                Some("lamp")
            } else if !(6..=17).contains(&x) && (y == 3 || y == 4 || y == 13) && !garden {
                Some("cargo")
            } else if (x == 9 || x == 15) && (y == 2 || y == 14) {
                Some("plant")
            } else {
                None
            };
            if let Some(name) = obj {
                stack.push(Atom::new(format!("/obj/relay/{name}")))
            }
        }
        stack.push(Atom::new(if wall {
            "/turf/bulkhead"
        } else if y == 8 {
            "/turf/deck/stripe"
        } else {
            "/turf/deck"
        }));
        stack.push(Atom::new(if garden {
            "/area/garden"
        } else {
            "/area/relay"
        }));
        map.set(p, stack.into())?;
    }
    let bytes = howling_formats::serialize(&map, howling_formats::Format::Tgm, "\n")?;
    std::fs::write(dir.join("Relay.dmm"), bytes)?;
    let env = howling_environment::Environment::read(&dir.join("Relay.dme"))?;
    let atlas = howling_assets::Atlas::build(&env, &map);
    assert!(atlas.errors.is_empty());
    howling_renderer::export_png(
        File::create(dir.join("Relay.png"))?,
        &map,
        &atlas,
        Pos::new(1, 1, 1),
        Pos::new(23, 15, 1),
        &[],
    )?;
    Ok(())
}

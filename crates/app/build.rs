use image::imageops::{FilterType, resize};
use std::{fs, path::PathBuf};

fn main() {
    const LOGO: &str = "../../docs/images/howlingvoid.png";
    println!("cargo:rerun-if-changed={LOGO}");
    let logo = image::open(LOGO).expect("HowlingVoid logo").to_rgba8();
    let raster = |n: u32| {
        let mut icon = resize(&logo, n, n, FilterType::Lanczos3);
        let half = n as f32 / 2.;
        let radius = half * 0.35;
        for (x, y, pixel) in icon.enumerate_pixels_mut() {
            let edge = |v: u32| ((v as f32 + 0.5 - half).abs() - half + radius).max(0.);
            let coverage = (radius + 0.5 - edge(x).hypot(edge(y))).clamp(0., 1.);
            pixel[3] = (pixel[3] as f32 * coverage).round() as u8;
        }
        icon.into_raw()
    };
    println!("cargo:rerun-if-changed=build.rs");
    let dir = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    fs::write(dir.join("icon.rgba"), raster(64)).unwrap();
    fs::write(dir.join("brand.rgba"), raster(192)).unwrap();
    fs::write(dir.join("mark.rgba"), raster(24)).unwrap();
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let sizes = [16u32, 24, 32, 48, 64, 128, 256];
    let mut header = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut data = Vec::new();
    for n in sizes {
        let mut frame = Vec::new();
        let mut png = png::Encoder::new(&mut frame, n, n);
        png.set_color(png::ColorType::Rgba);
        png.set_depth(png::BitDepth::Eight);
        png.write_header()
            .unwrap()
            .write_image_data(&raster(n))
            .unwrap();
        header.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        header.extend((frame.len() as u32).to_le_bytes());
        header.extend(((6 + 16 * sizes.len() + data.len()) as u32).to_le_bytes());
        data.extend(frame);
    }
    header.extend(data);
    let path = dir.join("HowlingDMM.ico");
    fs::write(&path, header).unwrap();
    winresource::WindowsResource::new()
        .set_icon(path.to_str().unwrap())
        .set("ProductName", "HowlingDMM")
        .set("FileDescription", "HowlingDMM Map Editor")
        .compile()
        .unwrap();
}

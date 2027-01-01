//! Exercise the real GPU renderer without taking over a user's desktop.
use howling_assets::Atlas;
use howling_core::*;
use howling_editor::Document;
use howling_environment::Environment;
use howling_formats::Source;
use howling_renderer::{Camera, Canvas, Preview};
use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let env = Environment::read(&PathBuf::from(args.next().unwrap()))?;
    let path = PathBuf::from(args.next().unwrap());
    let duration = Duration::from_secs(args.next().unwrap().to_string_lossy().parse()?);
    let temp = tempfile::tempdir()?;
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))?;
    println!("GPU {:?} pid={}", adapter.get_info(), std::process::id());
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))?;
    let format = wgpu::TextureFormat::Bgra8Unorm;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: 1920,
            height: 1080,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let start = Instant::now();
    let mut cycles = 0;
    let mut all = Vec::new();
    let mut peak_gpu = 0;
    while start.elapsed() < duration {
        let input = Source::read(fs::read(&path)?)?;
        let mut doc = Document::new(input.map.clone());
        let size = doc.map().size();
        let mut atlas = Atlas::build(&env, doc.map());
        let brush = Atom::new("/obj/structure/chair");
        atlas.add(&env, brush.clone());
        let mut canvas = Canvas::new(&device, &queue, format, &atlas);
        let mut cam = Camera::initial(doc.map());
        let mut times = vec![];
        for frame in 0..600 {
            let before = Instant::now();
            let theta = frame as f32 * 0.02;
            cam.z = 1 + (frame / 150 + cycles) % size.z;
            cam.center = [
                size.x as f32 * (0.5 + 0.32 * theta.sin()),
                size.y as f32 * (0.5 + 0.3 * (theta * 1.7).cos()),
            ];
            cam.zoom = 18. + 10. * theta.sin();
            match frame % 60 {
                0 => {
                    let p = cam.pick([0., 0.], size).unwrap();
                    let end = Pos::new((p.x + 8).min(size.x), (p.y + 3).min(size.y), p.z);
                    let writes = howling_tools::line(p, end)
                        .into_iter()
                        .map(|pos| {
                            (
                                pos,
                                howling_tools::paint(
                                    doc.map().get(pos).unwrap(),
                                    &brush,
                                    &doc.locks,
                                ),
                            )
                        })
                        .collect();
                    doc.commit(doc.revision(), writes)?;
                }
                10 => {
                    assert!(doc.undo().is_some())
                }
                20 => {
                    assert!(doc.redo().is_some())
                }
                _ => {}
            }
            canvas.update(
                (&device, &queue),
                (doc.map(), &atlas, doc.revision()),
                Preview {
                    writes: &Default::default(),
                    brush: None,
                    hidden: &[],
                },
                cam,
                [1920., 1080.],
            );
            peak_gpu = peak_gpu.max(canvas.cache_bytes());
            canvas.animate(&queue, start.elapsed().as_millis() as u64);
            let mut encoder = device.create_command_encoder(&Default::default());
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                });
                canvas.draw(&mut pass)
            }
            queue.submit([encoder.finish()]);
            device.poll(wgpu::PollType::wait_indefinitely())?;
            times.push(before.elapsed().as_micros());
            std::thread::sleep(Duration::from_millis(12).saturating_sub(before.elapsed()));
        }
        let out = temp.path().join("проверка записи.dmm");
        let verified = howling_persistence::save_copy(&out, &input, doc.map())?;
        let read = Source::read(fs::read(&out)?)?;
        assert!(read.map.equivalent(doc.map()) && verified.map.equivalent(doc.map()));
        assert!(doc.dirty());
        assert!(!read.map.equivalent(&input.map));
        fs::remove_file(out)?;
        all.extend_from_slice(&times);
        times.sort_unstable();
        cycles += 1;
        println!(
            "elapsed={} cycles={cycles} us p50={} p95={} p99={} max={}",
            start.elapsed().as_secs(),
            times[299],
            times[569],
            times[593],
            times[599]
        );
    }
    all.sort_unstable();
    if !all.is_empty() {
        let p = |n: usize| all[(all.len() * n).div_ceil(100) - 1];
        println!(
            "total_frames={} us p50={} p95={} p99={} peak_texture_buffers_bytes={peak_gpu}",
            all.len(),
            p(50),
            p(95),
            p(99)
        );
    }
    println!("PASS seconds={} cycles={cycles}", start.elapsed().as_secs());
    Ok(())
}

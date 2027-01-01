//! Run with cargo test --release --test gpu -- --ignored.
use howling_assets::Atlas;
use howling_core::*;
use howling_environment::Environment;
use howling_formats::Source;
use howling_renderer::{Camera, Canvas, Preview, export_png};
use wgpu::*;

#[test]
#[ignore = "requires a graphics adapter"]
fn canvas_matches_export_after_edits_visibility_preview_and_z() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo/Relay.dme");
    let env = Environment::read(&path).unwrap();
    let mut map = Source::read(include_bytes!("../../../demo/Relay.dmm").to_vec())
        .unwrap()
        .map;
    let atlas = Atlas::build(&env, &map);
    let adapter =
        pollster::block_on(Instance::default().request_adapter(&RequestAdapterOptions::default()))
            .unwrap();
    let (device, queue) =
        pollster::block_on(adapter.request_device(&DeviceDescriptor::default())).unwrap();
    let format = TextureFormat::Rgba8Unorm;
    let mut canvas = Canvas::new(&device, &queue, format, &atlas);
    let size = Extent3d {
        width: 23 * 32,
        height: 15 * 32,
        depth_or_array_layers: 1,
    };
    let pitch = (size.width * 4).next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT);
    let target = device.create_texture(&TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let pixels = device.create_buffer(&BufferDescriptor {
        label: None,
        size: u64::from(pitch * size.height),
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let chair = map.get(Pos::new(10, 12, 1)).unwrap().clone();
    let cell = Pos::new(4, 8, 1);
    let mut rev = 0;
    for step in 0..10 {
        let z = if step == 5 { 2 } else { 1 };
        let hidden = if step == 3 {
            vec!["/obj".to_owned()]
        } else {
            vec![]
        };
        let brush = (step == 1).then(|| (cell, chair.clone()));
        if step == 2 {
            map.set(cell, chair.clone()).unwrap();
            rev += 1;
        }
        let mut reference = map.clone();
        if let Some((pos, value)) = &brush {
            reference.set(*pos, value.clone()).unwrap();
        }
        let mut writes = std::collections::BTreeMap::new();
        if step == 7 || step == 8 {
            let p = Pos::new(4, 9, 1);
            let value = if step == 7 {
                chair.clone()
            } else {
                map.get(Pos::new(1, 1, 1)).unwrap().clone()
            };
            writes.insert(p, value.clone());
            reference.set(p, value).unwrap();
        }
        let mut expected = Vec::new();
        export_png(
            &mut expected,
            &reference,
            &atlas,
            Pos::new(1, 1, z),
            Pos::new(23, 15, z),
            &hidden,
        )
        .unwrap();
        let mut reader = png::Decoder::new(&expected[..]).read_info().unwrap();
        let mut raw = vec![0; reader.output_buffer_size()];
        reader.next_frame(&mut raw).unwrap();
        canvas.update(
            (&device, &queue),
            (&map, &atlas, rev),
            Preview {
                writes: &writes,
                brush,
                hidden: &hidden,
            },
            Camera {
                center: [11.5, 7.5],
                zoom: 32.,
                z,
            },
            [size.width as f32, size.height as f32],
        );
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let view = target.create_view(&Default::default());
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color::TRANSPARENT),
                        store: StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            canvas.draw(&mut pass);
        }
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &pixels,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(pitch),
                    rows_per_image: None,
                },
            },
            size,
        );
        queue.submit([encoder.finish()]);
        let (send, recv) = std::sync::mpsc::channel();
        pixels
            .slice(..)
            .map_async(MapMode::Read, move |r| send.send(r).unwrap());
        device.poll(PollType::wait_indefinitely()).unwrap();
        recv.recv().unwrap().unwrap();
        {
            let bytes = pixels.slice(..).get_mapped_range();
            for (row, (gpu, cpu)) in bytes
                .chunks_exact(pitch as usize)
                .zip(raw.chunks_exact(size.width as usize * 4))
                .enumerate()
            {
                if let Some(x) = gpu.iter().zip(cpu).position(|(a, b)| a.abs_diff(*b) > 1) {
                    panic!(
                        "frame {step}, pixel ({}, {row}), component {}, GPU {} vs CPU {}",
                        x / 4,
                        x % 4,
                        gpu[x],
                        cpu[x]
                    );
                }
            }
        }
        pixels.unmap();
    }
}

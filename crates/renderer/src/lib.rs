mod export;
pub mod minimap;
mod strips;
pub use export::{export_png, export_with, thumbnail, thumbnail_pixels};
use howling_assets::{Atlas, WIDTH};
use howling_core::*;
use wgpu::{util::DeviceExt, *};
#[derive(Clone, Copy)]
pub struct Camera {
    pub center: [f32; 2],
    pub zoom: f32,
    pub z: u32,
}
impl Camera {
    pub fn initial(map: &Map) -> Self {
        let size = map.size();
        let mut center = [size.x as f32 / 2., size.y as f32 / 2.];
        if size.x > 40 && size.y > 32 {
            let mut bins = std::collections::BTreeMap::new();
            for p in Pos::new(size.x, size.y, 1).positions() {
                if map
                    .get(p)
                    .is_some_and(|s| s.iter().any(|a| matches!(a.kind(), "obj" | "mob")))
                {
                    *bins.entry(((p.x - 1) / 20, (p.y - 1) / 16)).or_insert(0u32) += 1;
                }
            }
            if let Some(((bx, by), _)) = bins.into_iter().max_by_key(|&((x, y), n)| {
                let distance =
                    (x * 20 + 10).abs_diff(size.x / 2) + (y * 16 + 8).abs_diff(size.y / 2);
                n as i64 - distance as i64
            }) {
                center = [(bx * 20 + 10) as f32, (by * 16 + 8) as f32];
            }
        }
        Self {
            center,
            zoom: if size.x < 17 && size.y < 13 {
                48.
            } else if size.x <= 25 && size.y <= 18 {
                32.
            } else {
                22.
            },
            z: 1,
        }
    }
    pub fn world(&self, delta: [f32; 2]) -> [f32; 2] {
        [
            self.center[0] + delta[0] / self.zoom,
            self.center[1] - delta[1] / self.zoom,
        ]
    }
    pub fn pick(&self, delta: [f32; 2], size: Pos) -> Option<Pos> {
        let [x, y] = self.world(delta);
        let pos = Pos::new((x + 1.).floor() as u32, (y + 1.).floor() as u32, self.z);
        size.contains(pos).then_some(pos)
    }
    pub fn zoom_at(&mut self, delta: [f32; 2], factor: f32) {
        let before = self.world(delta);
        self.zoom = (self.zoom * factor).clamp(0.5, 160.);
        let after = self.world(delta);
        for i in 0..2 {
            self.center[i] += before[i] - after[i]
        }
    }
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Instance {
    bounds: [f32; 4],
    uv: [f32; 4],
    color: [u8; 4],
}
pub struct Canvas {
    cache: strips::Cache,
    below: Option<Box<strips::Cache>>,
    texture_bytes: u64,
    pipeline: RenderPipeline,
    group: BindGroup,
    uniform: Buffer,
}
pub struct Preview<'a> {
    pub writes: &'a std::collections::BTreeMap<Pos, Stack>,
    pub brush: Option<(Pos, Stack)>,
    pub hidden: &'a [String],
}
impl Canvas {
    pub fn new(device: &Device, queue: &Queue, format: TextureFormat, atlas: &Atlas) -> Self {
        let shader = device.create_shader_module(include_wgsl!("map.wgsl"));
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("Map"),
            layout: None,
            vertex: VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[VertexBufferLayout {
                    array_stride: std::mem::size_of::<Instance>() as u64,
                    step_mode: VertexStepMode::Instance,
                    attributes: &vertex_attr_array![0=>Float32x4,1=>Float32x4,2=>Unorm8x4],
                }],
            },
            fragment: Some(FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(ColorTargetState {
                    format,
                    blend: Some(BlendState::ALPHA_BLENDING),
                    write_mask: ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let texture = device.create_texture_with_data(
            queue,
            &TextureDescriptor {
                label: Some("DMI"),
                size: Extent3d {
                    width: WIDTH,
                    height: atlas.height(),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: TextureFormat::Rgba8Unorm,
                usage: TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            util::TextureDataOrder::LayerMajor,
            &atlas.data,
        );
        let uniform = device.create_buffer(&BufferDescriptor {
            label: None,
            size: 16,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::TextureView(
                        &texture.create_view(&Default::default()),
                    ),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: BindingResource::Sampler(&device.create_sampler(&Default::default())),
                },
            ],
        });
        Self {
            pipeline,
            group,
            uniform,
            cache: Default::default(),
            below: None,
            texture_bytes: atlas.data.len() as u64,
        }
    }
    pub fn show_below(&mut self, show: bool) {
        if show {
            self.below
                .get_or_insert_with(|| Box::new(strips::Cache::underlay()));
        } else {
            self.below = None;
        }
    }
    pub fn cache_bytes(&self) -> u64 {
        self.texture_bytes
            + self.cache.buffer_bytes()
            + self.below.as_ref().map_or(0, |c| c.buffer_bytes())
    }
    pub fn update(
        &mut self,
        gpu: (&Device, &Queue),
        scene: (&Map, &Atlas, u64),
        preview: Preview<'_>,
        camera: Camera,
        size: [f32; 2],
    ) {
        let (device, queue) = gpu;
        let (map, atlas, rev) = scene;
        let [x, y] = camera.center;
        let [w, h] = size.map(|v| v.max(1.) / camera.zoom / 2.);
        queue.write_buffer(
            &self.uniform,
            0,
            bytemuck::cast_slice(&[x, y, 1. / w, 1. / h]),
        );
        let pad = atlas.overhang.ceil();
        let size = map.size();
        let a = Pos::new(
            ((x - w - pad).clamp(0., size.x as f32) as u32 / 64) * 64 + 1,
            (y - h - pad).clamp(0., size.y as f32) as u32 + 1,
            camera.z,
        );
        let b = Pos::new(
            (((x + w + pad).clamp(0., size.x as f32) as u32 / 64 + 1) * 64).min(size.x),
            ((y + h + pad).clamp(0., size.y as f32) as u32 + 1).min(size.y),
            camera.z,
        );
        if camera.z == 1 {
            self.below = None;
        }
        if let Some(lower) = &mut self.below {
            let z = camera.z - 1;
            lower.update(
                (device, queue),
                (map, atlas, rev),
                Preview {
                    brush: None,
                    writes: &Default::default(),
                    hidden: preview.hidden,
                },
                Pos::new(a.x, a.y, z),
                Pos::new(b.x, b.y, z),
            );
        }
        self.cache
            .update((device, queue), (map, atlas, rev), preview, a, b);
    }
    pub fn animate(&mut self, queue: &Queue, ms: u64) -> Option<std::time::Duration> {
        self.cache
            .animate(queue, ms)
            .into_iter()
            .chain(self.below.as_mut().and_then(|c| c.animate(queue, ms)))
            .min()
    }
    pub fn draw(&self, pass: &mut RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        if let Some(lower) = &self.below {
            lower.draw(pass);
        }
        self.cache.draw(pass)
    }
}
fn buffer(d: &Device, size: u64) -> Buffer {
    d.create_buffer(&BufferDescriptor {
        label: Some("tiles"),
        size,
        usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

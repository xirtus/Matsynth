//! Looks at a traced scan from far to near, beside the scan, and times each way of drawing it.
//! `cargo run --release --features gpu --example trace_view -- SCANS STEM METRES OUT [--time]`
use mapsynth::trace::{Scan, Tracing, trace};
use mapsynth::trace_gpu::{Maps, Press, TRACE_BINDINGS_WGSL, TRACE_WGSL};
use std::path::Path;
use wgpu::util::DeviceExt;

const VIEW: &str = include_str!("trace_view.wgsl");

struct Card {
    device: wgpu::Device,
    queue: wgpu::Queue,
    clock: f64,
}

fn unit(v: [f32; 3]) -> [f32; 3] {
    let l = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    v.map(|x| x / l)
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// Eye `far` metres from a point of the ground, looking down at `tilt` radians from flat.
fn eye(to: [f32; 2], far: f32, tilt: f32, size: [u32; 2], metres: f32, texel: f32) -> [f32; 20] {
    let ahead = [0.0, -tilt.cos(), -tilt.sin()];
    let right = [1.0, 0.0, 0.0];
    // the ground runs right and down, so this frame is left-handed
    let up = cross(ahead, right).map(|v| -v);
    let up = if up[2] < 0.0 { up.map(|v| -v) } else { up };
    let at = [to[0], to[1] + tilt.cos() * far, tilt.sin() * far + 0.008];
    let wide = 0.5;
    let tall = wide * size[1] as f32 / size[0] as f32;
    let sun = unit([-0.62, -0.42, 0.52]);
    let mut out = [0.0; 20];
    for (i, (v, w)) in [(at, wide), (right, tall), (up, metres), (ahead, texel), (sun, 0.0)].into_iter().enumerate() {
        out[i * 4..i * 4 + 3].copy_from_slice(&v);
        out[i * 4 + 3] = w;
    }
    out
}

struct View {
    pipe: wgpu::RenderPipeline,
    smooth: wgpu::Sampler,
}

impl Card {
    fn view(&self, press: &Press, kind: u32, relief: bool) -> View {
        let d = &self.device;
        let source = format!("const KIND = {kind}; const RELIEF = {relief};\n{TRACE_BINDINGS_WGSL}{TRACE_WGSL}{VIEW}");
        let module = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(source.into()) });
        let image = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
            count: None,
        };
        let layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None },
                image(1),
                image(2),
                image(3),
                wgpu::BindGroupLayoutEntry { binding: 4, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
                image(5),
                image(6),
                image(7),
            ],
        });
        let pipe = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&layout), Some(&press.layout)], immediate_size: 0 })),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("screen"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("look"), compilation_options: Default::default(), targets: &[Some(wgpu::TextureFormat::Rgba8Unorm.into())] }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let smooth = d.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        View { pipe, smooth }
    }

    /// Draws `times` pictures; gives back the last one and the middle time of one, milliseconds.
    fn draw(&self, v: &View, maps: &Maps, grain: &Maps, recipe: &mapsynth::trace_gpu::Recipe, eye: &[f32; 20], size: [u32; 2], times: usize) -> (image::RgbaImage, f64) {
        let d = &self.device;
        let info = d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(eye), usage: wgpu::BufferUsages::UNIFORM });
        let (views, fine) = (maps.views(), grain.views());
        let bind = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &v.pipe.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: info.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&views[0]) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&views[1]) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&views[2]) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&v.smooth) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&fine[0]) },
                wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(&fine[1]) },
                wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(&fine[2]) },
            ],
        });
        let target = d.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let to = target.create_view(&Default::default());
        let marks = d.create_query_set(&wgpu::QuerySetDescriptor { label: None, ty: wgpu::QueryType::Timestamp, count: 2 });
        let buffer = |size, usage| d.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage, mapped_at_creation: false });
        let read = |b: &wgpu::Buffer| {
            b.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("map"));
            d.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
            let v = b.slice(..).get_mapped_range().expect("mapped").to_vec();
            b.unmap();
            v
        };
        let ticks = buffer(16, wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC);
        let ticks_back = buffer(16, wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ);
        let mut spent = Vec::new();
        for _ in 0..times {
            let mut enc = d.create_command_encoder(&Default::default());
            {
                let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &to, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
                    timestamp_writes: Some(wgpu::RenderPassTimestampWrites { query_set: &marks, beginning_of_pass_write_index: Some(0), end_of_pass_write_index: Some(1) }),
                    ..Default::default()
                });
                pass.set_pipeline(&v.pipe);
                pass.set_bind_group(0, &bind, &[]);
                pass.set_bind_group(1, &recipe.bind, &[]);
                pass.draw(0..3, 0..1);
            }
            enc.resolve_query_set(&marks, 0..2, &ticks, 0);
            enc.copy_buffer_to_buffer(&ticks, 0, &ticks_back, 0, 16);
            self.queue.submit([enc.finish()]);
            let t: Vec<u64> = read(&ticks_back).chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().expect("eight"))).collect();
            spent.push(t[1].wrapping_sub(t[0]) as f64 * self.clock / 1e6);
        }
        spent.sort_by(f64::total_cmp);
        let img = image::RgbaImage::from_raw(size[0], size[1], self.read(&target)).expect("a picture");
        (img, spent[spent.len() / 2])
    }
}

impl Card {
    /// The largest level of a texture, rows packed tight.
    fn read(&self, t: &wgpu::Texture) -> Vec<u8> {
        let row = t.width() * t.format().block_copy_size(None).expect("plain texels");
        let wide = row.next_multiple_of(256);
        let back = self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (wide * t.height()) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut enc = self.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(t.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &back, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(wide), rows_per_image: None } }, t.size());
        self.queue.submit([enc.finish()]);
        back.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("map"));
        self.device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
        let v = back.slice(..).get_mapped_range().expect("mapped");
        v.chunks_exact(wide as usize).flat_map(|r| r[..row as usize].to_vec()).collect()
    }
}

/// A scan as an engine holds it.
fn scan_maps(card: &Card, press: &Press, dir: &Path, stem: &str, k: &str) -> Maps {
    let open = |what: &str| image::open(dir.join(format!("{stem}_{what}_{k}.jpg"))).expect("a map of the scan").into_rgb8();
    let (c, n, r, a, h) = (open("diff"), open("nor_gl"), open("rough"), open("ao"), open("disp"));
    let color: Vec<[u8; 4]> = c.pixels().map(|p| [p[0], p[1], p[2], 255]).collect();
    // to the right and down
    let normal: Vec<[u8; 2]> = n.pixels().map(|p| [p[0], 255 - p[1]]).collect();
    let rest: Vec<[u8; 4]> = r.pixels().zip(a.pixels()).zip(h.pixels()).map(|((r, a), h)| [r[0], a[0], (h[0] as f32 * 0.55) as u8, 255]).collect();
    press.upload(&card.device, &card.queue, c.width(), &color, &normal, &rest)
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (dir, stem, metres, out) = (Path::new(&a[0]), &a[1], a[2].parse::<f32>().expect("metres"), Path::new(&a[3]));
    std::fs::create_dir_all(out).expect("a folder");
    let file = out.join(format!("{stem}.trace"));
    if !file.exists() || a.iter().any(|x| x == "--again") {
        let (t, _) = trace(&Scan::load(dir, stem, metres).expect("a scan"), 128);
        std::fs::write(&file, t.pack()).expect("written");
    }
    let bytes = std::fs::read(&file).expect("a tracing");
    let drawing = Tracing::unpack(&bytes).expect("a tracing");

    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() })).expect("a card");
    let features = wgpu::Features::TIMESTAMP_QUERY | adapter.features() & wgpu::Features::TEXTURE_COMPRESSION_BC;
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { required_features: features, required_limits: adapter.limits(), ..Default::default() })).expect("a device");
    let clock = queue.get_timestamp_period() as f64;
    let card = Card { device, queue, clock };
    println!("card {}, recipe {} bytes on disk", adapter.get_info().name, bytes.len());
    let press = Press::new(&card.device);
    let recipe = press.load(&card.device, &card.queue, &drawing);
    let wait = || card.device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
    let baked = |n: u32| {
        wait();
        let t = std::time::Instant::now();
        let m = press.bake(&card.device, &card.queue, &recipe, n);
        wait();
        println!("baked {n}: {:.1} ms, {:.2} MB", t.elapsed().as_secs_f64() * 1e3, m.bytes as f64 / 1e6);
        m
    };
    let (one, two, four) = (scan_maps(&card, &press, dir, stem, "1k"), scan_maps(&card, &press, dir, stem, "4k"), baked(1024));
    let big = baked(4096);
    let tiny = baked(256);
    let grain = press.grain(&card.device, &card.queue, &recipe, drawing.size / 1024.0, 1024);
    println!("scan 1k {:.2} MB, 4k {:.2} MB, recipe live {:.2} MB", one.bytes as f64 / 1e6, two.bytes as f64 / 1e6, recipe.bytes as f64 / 1e6);
    if let Some(i) = a.iter().position(|x| x == "--maps") {
        let n: u32 = a[i + 1].parse().expect("texels");
        let [c, m, r] = press.plain(&card.device, &card.queue, &recipe, n).map(|t| card.read(&t));
        let at = |d: &[u8], x: u32, y: u32, k: usize, s: usize| d[(y * n + x) as usize * s + k];
        // names and layout of a scan, so that anything that takes a scan takes these
        let save = |what: &str, f: &dyn Fn(u32, u32) -> [u8; 3]| image::RgbImage::from_fn(n, n, |x, y| image::Rgb(f(x, y))).save(out.join(format!("{stem}_{what}_1k.png"))).expect("saved");
        save("diff", &|x, y| [0, 1, 2].map(|k| at(&c, x, y, k, 4)));
        save("nor_gl", &|x, y| {
            let v = [at(&m, x, y, 0, 2), 255 - at(&m, x, y, 1, 2)];
            let f = v.map(|v| v as f32 / 127.5 - 1.0);
            [v[0], v[1], (((1.0 - f[0] * f[0] - f[1] * f[1]).max(0.0).sqrt() + 1.0) * 127.5) as u8]
        });
        for (k, what) in ["rough", "ao", "disp"].into_iter().enumerate() {
            save(what, &|x, y| [at(&r, x, y, k, 4); 3]);
        }
        return;
    }
    let time = a.iter().any(|x| x == "--time");
    let size = if time { [1920, 1080] } else { [800, 500] };
    let ways: [(&str, &Maps, u32, f32); 7] =
        [("scan-1k", &one, 0, 1024.0), ("scan-4k", &two, 0, 4096.0), ("baked-1k", &four, 0, 1024.0), ("baked-1k-grain", &four, 1, 1024.0), ("baked-1k-extra", &four, 3, 1024.0), ("baked-4k", &big, 0, 4096.0), ("live", &tiny, 2, 256.0)];
    for relief in [true, false] {
        if !relief && !time {
            continue;
        }
        let pipes: Vec<View> = (0..4).map(|k| card.view(&press, k, relief)).collect();
        for (name, far, tilt) in [("street", 6.0, 0.30), ("standing", 1.6, 0.9), ("knee", 0.40, 0.75), ("hand", 0.09, 0.95), ("lens", 0.015, 1.1)] {
            let mut line = format!("{name:9} relief {relief:5}");
            for (way, maps, kind, n) in ways {
                let e = eye([0.5365, 0.262], far, tilt, size, drawing.size, drawing.size / n);
                let (img, ms) = card.draw(&pipes[kind as usize], maps, &grain, &recipe, &e, size, if time { 31 } else { 1 });
                line += &format!("  {way} {ms:.3}");
                if relief {
                    img.save(out.join(format!("{name}-{way}.png"))).expect("saved");
                }
            }
            println!("{line}");
        }
    }
}

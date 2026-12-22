//! Light memory baked on the graphics card, checked byte for byte against the CPU bake, then
//! timed: whole tile, a dug hole, and relighting one 1080p frame's worth of points.
//! `cargo run --release --features gpu --example horizon_gpu -- [PRESET] [SIZE]`
//! Exits with an error when the card disagrees with the CPU.
use matsynth::horizon::{self, Sun};
use matsynth::horizon_gpu::{HORIZON_SUN_WGSL, HorizonGpu};
use matsynth::presets;
use std::time::Instant;
use wgpu::util::DeviceExt;

const RELIGHT: &str = "
@group(0) @binding(0) var<storage, read> horizon: array<u32>;
@group(0) @binding(1) var<storage, read_write> lit: array<f32>;
@group(0) @binding(2) var<uniform> q: vec4f; // side, azimuths, sun azimuth, sine of elevation
@compute @workgroup_size(64)
fn relight(@builtin(global_invocation_id) id: vec3u, @builtin(num_workgroups) g: vec3u) {
    let i = id.y * g.x * 64u + id.x;
    if (i >= arrayLength(&lit)) { return; }
    let n = u32(q.x);
    lit[i] = horizon_sun(i % (n * n), u32(q.y), q.z, q.w, 0.02);
}";

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
}

impl Gpu {
    fn run(&self, f: impl FnOnce(&mut wgpu::CommandEncoder)) -> f64 {
        let mut enc = self.device.create_command_encoder(&Default::default());
        f(&mut enc);
        let t = Instant::now();
        self.queue.submit([enc.finish()]);
        self.device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
        t.elapsed().as_secs_f64() * 1000.0
    }

    fn read(&self, b: &wgpu::Buffer) -> Vec<u8> {
        let out = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: b.size(),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        self.run(|e| e.copy_buffer_to_buffer(b, 0, &out, 0, b.size()));
        out.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("map"));
        self.device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
        out.slice(..).get_mapped_range().expect("mapped").to_vec()
    }
}

/// Largest byte difference and the share of bytes more than one step apart.
fn compare(a: &[u8], b: &[u8]) -> (u8, f64) {
    let worst = a.iter().zip(b).map(|(x, y)| x.abs_diff(*y)).max().unwrap_or(0);
    let off = a.iter().zip(b).filter(|(x, y)| x.abs_diff(**y) > 1).count();
    (worst, off as f64 / a.len() as f64)
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let name = a.get(1).map(String::as_str).unwrap_or("cobblestone_square");
    let n: usize = a.get(2).map_or(1024, |s| s.parse().expect("size"));
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .expect("a graphics card");
    let info = adapter.get_info();
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_limits: adapter.limits(),
        ..Default::default()
    }))
    .expect("device");
    let gpu = Gpu { device, queue };
    println!("{} ({:?}, {:?}); {name} at {n}x{n}, 16 azimuths", info.name, info.device_type, info.backend);

    let m = presets::get(name).expect("preset").grow(n);
    let mut h = m.height.clone();
    let mut g = HorizonGpu::new(&gpu.device, &h, m.size_m, 16);
    let whole = median((0..5).map(|_| gpu.run(|e| g.bake(&gpu.device, e))).collect());
    let t = Instant::now();
    let mut cpu = horizon::bake(&h, m.size_m, 16);
    let cpu_ms = t.elapsed().as_secs_f64() * 1000.0;
    let (worst, off) = compare(&cpu.sin, &gpu.read(g.buffer()));
    println!("whole tile: card {whole:.2} ms, CPU {cpu_ms:.0} ms; largest difference {worst} of 255, {:.4}% of bytes differ by more than 1", off * 100.0);
    let mut ok = off < 1e-3;

    // A 6 cm hole, then only its surroundings baked again.
    let r = (0.03 / m.size_m * n as f32) as i32;
    let c = n as i32 / 2;
    for y in -r..=r {
        for x in -r..=r {
            let d = ((x * x + y * y) as f32).sqrt() / r as f32;
            if d < 1.0 {
                *h.at_mut(c + x, c + y) -= 0.012 * (1.0 - d * d);
            }
        }
    }
    gpu.queue.write_buffer(g.height(), 0, bytemuck::cast_slice(&h.d));
    g.set_top(h.range().1);
    let (lo, hi) = ((c - r, c - r), (c + r, c + r));
    let dig = median((0..9).map(|_| gpu.run(|e| g.rebake(&gpu.device, e, lo, hi, 64))).collect());
    let count = horizon::rebake(&mut cpu, &h, m.size_m, lo, hi, 64);
    let (worst, off) = compare(&cpu.sin, &gpu.read(g.buffer()));
    println!("6 cm hole:  card {dig:.2} ms for {count} texels; largest difference {worst} of 255, {:.4}% differ by more than 1", off * 100.0);
    ok &= off < 1e-3;

    let module = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("relight"),
        source: wgpu::ShaderSource::Wgsl(format!("{HORIZON_SUN_WGSL}{RELIGHT}").into()),
    });
    let pipe = gpu.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("relight"),
        layout: None,
        module: &module,
        entry_point: Some("relight"),
        compilation_options: Default::default(),
        cache: None,
    });
    let points = 1920 * 1080usize;
    let lit = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("lit"),
        size: points as u64 * 4,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let sun = Sun { azim: 1.1, sin: 0.3 };
    let q = gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("sun"),
        contents: bytemuck::cast_slice(&[n as f32, 16.0, sun.azim, sun.sin]),
        usage: wgpu::BufferUsages::UNIFORM,
    });
    let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipe.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: g.buffer().as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: lit.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: q.as_entire_binding() },
        ],
    });
    let relight = median(
        (0..15)
            .map(|_| {
                gpu.run(|e| {
                    let mut pass = e.begin_compute_pass(&Default::default());
                    pass.set_pipeline(&pipe);
                    pass.set_bind_group(0, &bind, &[]);
                    pass.dispatch_workgroups(1920 / 64, 1080, 1);
                })
            })
            .collect(),
    );
    let got = gpu.read(&lit);
    let worst = got
        .chunks_exact(4)
        .enumerate()
        .map(|(i, b)| {
            let i = i % (n * n);
            (f32::from_le_bytes([b[0], b[1], b[2], b[3]]) - cpu.sun(i % n, i / n, sun, 0.02)).abs()
        })
        .fold(0.0f32, f32::max);
    // One byte of horizon is 1/255 of sine: 0.2 of the 0.02-wide penumbra.
    println!("sun on 1920x1080 points: card {relight:.2} ms; largest difference from the CPU {worst:.3}");
    ok &= worst < 0.45;
    println!("{}", if ok { "PASS: the card matches the CPU" } else { "FAIL: the card and the CPU disagree" });
    std::process::exit(!ok as i32);
}


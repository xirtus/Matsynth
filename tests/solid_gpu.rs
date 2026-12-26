//! The shader's materials are the Rust ones: thousands of random points of every material, face
//! and state, looked at by both. Needs an adapter (`apt install mesa-vulkan-drivers` has one).
#![cfg(feature = "gpu")]
use mapsynth::rng::Rng;
use mapsynth::cloth::{self, Spot};
use mapsynth::earth::{self, EARTH_WGSL, Earth, Here};
use mapsynth::{hide, pile};
use mapsynth::solid::{At, Face, Matter, SOLID_WGSL, TOOLS_WGSL, look};
use wgpu::util::DeviceExt;

const N: usize = 6000;

const MAIN: &str = "
@group(0) @binding(0) var<storage, read> points: array<SolidAt>;
@group(0) @binding(1) var<storage, read_write> seen: array<SolidLook>;
@compute @workgroup_size(64) fn main(@builtin(global_invocation_id) id: vec3u) {
    if (id.x < arrayLength(&points)) { seen[id.x] = solid_look(points[id.x]); }
}";

fn points(m: Matter) -> Vec<At> {
    let mut r = Rng::new(m.id() as u64 + 5);
    (0..N)
        .map(|i| {
            let half = [0.6, r.range(0.04, 0.12), r.range(0.004, 0.02)];
            let (axis, sign) = (i % 3, if r.f() < 0.8 { 1.0 } else { -1.0 });
            let mut p: [f32; 3] = std::array::from_fn(|k| r.range(-1.0, 1.0) * half[k]);
            let mut n = [0.0; 3];
            p[axis] = sign * half[axis];
            n[axis] = sign;
            let state = i % 5;
            At {
                p,
                n,
                half,
                seed: (r.f() * 9000.0) as u32,
                px: [0.0001, 0.0004, 0.002][i % 7 % 3],
                face: [Face::Finished, Face::Finished, Face::Sawn, Face::Broken][i % 4],
                tint: None,
                burn: if state == 3 { r.f() } else { 0.0 },
                wet: if state == 4 { r.f() } else { 0.0 },
                wear: if state >= 2 { r.f() } else { 0.0 },
            }
        })
        .collect()
}

/// Runs a compute shader over the bytes of its binding 0 and gives back binding 1.
struct Card {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipe: wgpu::ComputePipeline,
}

impl Card {
    fn new(source: String) -> Self {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).expect("adapter");
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).expect("device");
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(source.into()) });
        let pipe = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: None, layout: None, module: &module, entry_point: Some("main"), compilation_options: Default::default(), cache: None });
        Self { device, queue, pipe }
    }

    fn run(&self, points: &[u8], size: u64) -> Vec<f32> {
        let device = &self.device;
        let input = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: points, usage: wgpu::BufferUsages::STORAGE });
        let buf = |usage| device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage, mapped_at_creation: false });
        let out = buf(wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC);
        let back = buf(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ);
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.pipe.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: input.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: out.as_entire_binding() }],
        });
        let mut enc = device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_pipeline(&self.pipe);
            pass.set_bind_group(0, &bind, &[]);
            pass.dispatch_workgroups(N.div_ceil(64) as u32, 1, 1);
        }
        enc.copy_buffer_to_buffer(&out, 0, &back, 0, size);
        self.queue.submit([enc.finish()]);
        back.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("map"));
        device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
        let data = back.slice(..).get_mapped_range().expect("mapped").to_vec();
        data.chunks_exact(4).map(|c| f32::from_ne_bytes([c[0], c[1], c[2], c[3]])).collect()
    }
}

#[test]
fn the_shader_grows_the_same_materials() {
    let card = Card::new(format!("{SOLID_WGSL}\n{MAIN}"));
    let mut bad = Vec::new();
    for &m in Matter::ALL {
        let at = points(m);
        let mut bytes: Vec<u8> = Vec::with_capacity(N * 80);
        for a in &at {
            let t = m.tint();
            let f = |v: f32| v.to_ne_bytes();
            for v in [a.p, a.n, a.half] {
                v.iter().chain(&[0.0]).for_each(|v| bytes.extend(f(*v)));
            }
            t.iter().for_each(|v| bytes.extend(f(*v)));
            for v in [m.id(), a.seed, a.face as u32] {
                bytes.extend(v.to_ne_bytes());
            }
            for v in [a.px, a.burn, a.wet, a.wear, 0.0, 0.0] {
                bytes.extend(f(v));
            }
        }
        assert_eq!(bytes.len(), N * 96);
        // vec3 albedo, pad, vec3 normal, rough, height, metal -> 48 bytes with the alignment
        let v = card.run(&bytes, (N * 48) as u64);
        let stride = 12;
        let (mut mean, mut off, mut tilt) = (0.0f64, 0usize, 0usize);
        for (a, g) in at.iter().zip(v.chunks_exact(stride)) {
            let c = look(m, a);
            let d = (0..3).map(|k| (c.albedo[k] - g[k]).abs()).fold((c.rough - g[7]).abs().max((c.metal - g[9]).abs()), f32::max);
            let dn = (0..3).map(|k| (c.normal[k] - g[4 + k]).abs()).fold(0.0, f32::max);
            mean += f64::from(d) / N as f64;
            off += usize::from(!(d < 0.002));
            tilt += usize::from(!(dn < 0.02));
        }
        println!("{:13} mean difference {mean:.5}, colour off at {off} of {N}, normal off at {tilt}", m.name());
        if off > N / 100 || tilt > N / 50 {
            bad.push(m.name());
        }
    }
    assert!(bad.is_empty(), "the shader and the Rust disagree on {bad:?}");
}

const EARTH_MAIN: &str = "
@group(0) @binding(0) var<storage, read> points: array<EarthAt>;
@group(0) @binding(1) var<storage, read_write> seen: array<EarthLook>;
@compute @workgroup_size(64) fn main(@builtin(global_invocation_id) id: vec3u) {
    if (id.x < arrayLength(&points)) { seen[id.x] = earth_look(points[id.x]); }
}";

#[test]
fn the_shader_grows_the_same_ground() {
    let card = Card::new(format!("{TOOLS_WGSL}\n{EARTH_WGSL}\n{EARTH_MAIN}"));
    let mut bad = Vec::new();
    for &e in Earth::ALL {
        let mut r = Rng::new(e.id() as u64 + 3);
        let at: Vec<Here> = (0..N)
            .map(|i| Here {
                p: [r.range(-30.0, 30.0), r.range(-1.0, 1.0), r.range(-30.0, 30.0)],
                n: if i % 3 == 0 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] },
                deep: r.range(-0.1, 0.8).max(0.0),
                px: [0.0003, 0.001, 0.01][i % 7 % 3],
                loose: r.range(-20.0, 20.0).max(0.0),
                sat: r.f(),
                film: r.range(-0.02, 0.01).max(0.0),
                wear: r.f(),
                cover: r.f(),
            })
            .collect();
        let mut bytes: Vec<u8> = Vec::with_capacity(N * 64);
        for a in &at {
            let f = |v: f32| v.to_ne_bytes();
            [a.p[0], a.p[1], a.p[2], a.deep, a.n[0], a.n[1], a.n[2], a.px].iter().for_each(|v| bytes.extend(f(*v)));
            bytes.extend(e.id().to_ne_bytes());
            [a.loose, a.sat, a.film, a.wear, a.cover, 0.0, 0.0].iter().for_each(|v| bytes.extend(f(*v)));
        }
        let v = card.run(&bytes, (N * 32) as u64);
        let (mut mean, mut off, mut tilt) = (0.0f64, 0usize, 0usize);
        for (a, g) in at.iter().zip(v.chunks_exact(8)) {
            let c = earth::look(e, a);
            let d = (0..3).map(|k| (c.albedo[k] - g[k]).abs()).fold((c.rough - g[3]).abs(), f32::max);
            let dn = (0..3).map(|k| (c.normal[k] - g[4 + k]).abs()).fold(0.0, f32::max);
            mean += f64::from(d) / N as f64;
            off += usize::from(!(d < 0.002));
            tilt += usize::from(!(dn < 0.02));
        }
        println!("{:13} mean difference {mean:.5}, colour off at {off} of {N}, normal off at {tilt}", e.name());
        if off > N / 100 || tilt > N / 50 {
            bad.push(e.name());
        }
    }
    assert!(bad.is_empty(), "the shader and the Rust disagree on {bad:?}");
}

const CLOTH_MAIN: &str = "
struct Ask { uv: vec2f, px: f32, seed: u32, width: f32, wear: f32, kind: u32, rip: f32 };
@group(0) @binding(0) var<storage, read> points: array<Ask>;
@group(0) @binding(1) var<storage, read_write> seen: array<ClothLook>;
@compute @workgroup_size(64) fn main(@builtin(global_invocation_id) id: vec3u) {
    if (id.x < arrayLength(&points)) {
        let p = points[id.x];
        seen[id.x] = cloth_look(p.kind, ClothSpot(p.uv, p.px, p.seed, p.width, p.wear, p.rip));
    }
}";

#[test]
fn the_shader_weaves_the_same_cloth() {
    let card = Card::new(format!("{TOOLS_WGSL}\n{}\n{CLOTH_MAIN}", cloth::cloth_wgsl()));
    let mut bad = Vec::new();
    for (kind, (name, c)) in cloth::CLOTHS.iter().enumerate() {
        let mut r = Rng::new(kind as u64 + 3);
        let at: Vec<Spot> = (0..N)
            .map(|i| Spot { uv: [r.range(-1.0, 1.0), r.range(-1.0, 1.0)], px: [0.00002, 0.0001, 0.0004, 0.003][i % 4], seed: (r.f() * 1e9) as u32, width: 0.65, wear: if i % 3 == 0 { r.f() } else { 0.0 }, rip: if i % 5 == 0 { r.f() } else { 0.0 } })
            .collect();
        let mut bytes: Vec<u8> = Vec::with_capacity(N * 32);
        for a in &at {
            [a.uv[0], a.uv[1], a.px].iter().for_each(|v| bytes.extend(v.to_ne_bytes()));
            bytes.extend(a.seed.to_ne_bytes());
            [a.width, a.wear].iter().for_each(|v| bytes.extend(v.to_ne_bytes()));
            bytes.extend((kind as u32).to_ne_bytes());
            bytes.extend(a.rip.to_ne_bytes());
        }
        // vec3 albedo, height, open, cover, rough, pad, vec2 along, metal, thread
        let v = card.run(&bytes, (N * 48) as u64);
        let (mut mean, mut off, mut deep) = (0.0f64, 0usize, 0usize);
        for (a, g) in at.iter().zip(v.chunks_exact(12)) {
            let l = cloth::look(c, a);
            let d = (0..3).map(|k| (l.albedo[k] - g[k]).abs()).fold((l.cover - g[5]).abs().max((l.rough - g[6]).abs().max((l.metal - g[10]).abs())), f32::max);
            mean += f64::from(d) / N as f64;
            off += usize::from(!(d < 0.01));
            deep += usize::from(!((l.height - g[3]).abs() < 0.00002));
        }
        println!("{name:13} mean difference {mean:.5}, colour off at {off} of {N}, height off at {deep}");
        if off > N / 50 || deep > N / 50 {
            bad.push(*name);
        }
    }
    assert!(bad.is_empty(), "the shader and the Rust disagree on {bad:?}");
}

const PILE_MAIN: &str = "
struct PileAsk { p: vec3f, px: f32, n: vec3f, seed: u32, brush: vec3f, kind: u32, v: vec3f, a: f32, l: vec3f, b: f32 };
struct PileSaid { way: vec3f, tone: f32, light: vec3f, height: f32 };
@group(0) @binding(0) var<storage, read> points: array<PileAsk>;
@group(0) @binding(1) var<storage, read_write> seen: array<PileSaid>;
@compute @workgroup_size(64) fn main(@builtin(global_invocation_id) id: vec3u) {
    if (id.x < arrayLength(&points)) {
        let p = points[id.x];
        let c = pile_kind(p.kind);
        let s = pile_stand(c, p.p, p.n, p.brush, p.seed, p.px);
        seen[id.x] = PileSaid(s.way, s.tone, pile_glance(c, vec3f(0.30, 0.02, 0.06), s.way, p.n, p.v, p.l), s.height);
    }
}";

#[test]
fn the_shader_brushes_the_same_velvet() {
    let card = Card::new(format!("{TOOLS_WGSL}\n{}\n{PILE_MAIN}", pile::pile_wgsl()));
    let mut r = Rng::new(8);
    let dir = |r: &mut Rng| {
        let v: [f32; 3] = std::array::from_fn(|_| r.range(-1.0, 1.0));
        let l = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(0.01);
        v.map(|x| x / l)
    };
    let ask: Vec<_> = (0..N).map(|i| {
        let n = dir(&mut r);
        // both on the outer side
        let mut out = || { let d = dir(&mut r); let k = (0..3).map(|k| d[k] * n[k]).sum::<f32>(); if k < 0.0 { d.map(|x| -x) } else { d } };
        let (v, l) = (out(), out());
        let p: [f32; 3] = std::array::from_fn(|_| r.range(-0.8, 0.8));
        (i % pile::PILES.len(), p, [0.00004f32, 0.0002, 0.001, 0.004][i / 4 % 4], n, (r.f() * 1e9) as u32, v, l)
    }).collect();
    let mut bytes: Vec<u8> = vec![];
    for (kind, p, px, n, seed, v, l) in &ask {
        let mut put = |a: &[f32; 3], w: [u8; 4]| { a.iter().for_each(|x| bytes.extend(x.to_ne_bytes())); bytes.extend(w) };
        put(p, px.to_ne_bytes());
        put(n, seed.to_ne_bytes());
        put(&[0.0, -1.0, 0.0], (*kind as u32).to_ne_bytes());
        put(v, [0; 4]);
        put(l, [0; 4]);
    }
    let g = card.run(&bytes, (N * 32) as u64);
    let mut off = 0;
    for ((kind, p, px, n, seed, v, l), g) in ask.iter().zip(g.chunks_exact(8)) {
        let c = &pile::PILES[*kind].1;
        let s = pile::stand(c, *p, *n, [0.0, -1.0, 0.0], *seed, *px);
        let f = pile::glance(c, [0.30, 0.02, 0.06], s.way, *n, *v, *l);
        let near = (0..3).all(|k| (s.way[k] - g[k]).abs() < 0.01 && (f[k] - g[4 + k]).abs() < 0.02 * (0.05 + f[k])) && (s.tone - g[3]).abs() < 0.01 && (s.height - g[7]).abs() < 0.00002;
        off += usize::from(!near);
    }
    println!("off at {off} of {N}");
    assert!(off < N / 50);
}

const HIDE_MAIN: &str = "
struct HideAsk { p: vec3f, px: f32, seed: u32, wear: f32, kind: u32, a: f32 };
struct HideSaid { tone: f32, height: f32, rough: f32, a: f32 };
@group(0) @binding(0) var<storage, read> points: array<HideAsk>;
@group(0) @binding(1) var<storage, read_write> seen: array<HideSaid>;
@compute @workgroup_size(64) fn main(@builtin(global_invocation_id) id: vec3u) {
    if (id.x < arrayLength(&points)) {
        let p = points[id.x];
        let s = hide_skin(hide_kind(p.kind), p.p, p.seed, p.px, p.wear);
        seen[id.x] = HideSaid(s.tone, s.height, s.rough, 0.0);
    }
}";

#[test]
fn the_shader_tans_the_same_hide() {
    let card = Card::new(format!("{TOOLS_WGSL}\n{}\n{HIDE_MAIN}", hide::hide_wgsl()));
    let mut r = Rng::new(12);
    let ask: Vec<([f32; 3], f32, u32, f32, usize)> = (0..N).map(|i| (std::array::from_fn(|_| r.range(-0.8, 0.8)), [0.00005, 0.0003, 0.001, 0.004][i / 4 % 4], (r.f() * 1e9) as u32, r.f(), i % hide::HIDES.len())).collect();
    let mut bytes: Vec<u8> = vec![];
    for (p, px, seed, wear, kind) in &ask {
        p.iter().chain([px]).for_each(|x| bytes.extend(x.to_ne_bytes()));
        bytes.extend(seed.to_ne_bytes());
        bytes.extend(wear.to_ne_bytes());
        bytes.extend((*kind as u32).to_ne_bytes());
        bytes.extend([0; 4]);
    }
    let g = card.run(&bytes, (N * 16) as u64);
    let off = ask.iter().zip(g.chunks_exact(4)).filter(|((p, px, seed, wear, kind), g)| {
        let s = hide::skin(&hide::HIDES[*kind].1, *p, *seed, *px, *wear);
        (s.tone - g[0]).abs() > 0.02 || (s.height - g[1]).abs() > 0.000008 || (s.rough - g[2]).abs() > 0.01
    }).count();
    println!("off at {off} of {N}");
    assert!(off < N / 50);
}

const SNOW_MAIN: &str = "
@group(0) @binding(0) var<storage, read> points: array<SnowAt>;
@group(0) @binding(1) var<storage, read_write> seen: array<SnowLook>;
@compute @workgroup_size(64) fn main(@builtin(global_invocation_id) id: vec3u) {
    if (id.x < arrayLength(&points)) {
        let a = points[id.x];
        var l = snow_look(a);
        // the sparks ride along in the third colour of the reach
        l.reach.z = snow_glint(a.p, vec3f(0.36, 0.8, 0.48), a.px, 1.0);
        seen[id.x] = l;
    }
}";

#[test]
fn the_shader_lays_the_same_snow() {
    use mapsynth::snow::{At as Snow, SNOW_WGSL, glint, look};
    let card = Card::new(format!("{TOOLS_WGSL}\n{SNOW_WGSL}\n{SNOW_MAIN}"));
    let mut r = Rng::new(3);
    let at: Vec<Snow> = (0..N)
        .map(|i| Snow {
            p: [r.range(-8.0, 8.0), r.range(-1.0, 1.0), r.range(-8.0, 8.0)],
            n: if i % 3 == 0 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] },
            px: [0.0004, 0.001, 0.01][i % 7 % 3],
            rho: r.range(40.0, 917.0),
            grain: r.range(0.0001, 0.001),
            broken: r.range(-1.0, 1.0).max(0.0),
            groomed: r.range(-1.0, 1.0).max(0.0),
            wind: r.range(-1.0, 1.0).max(0.0),
            turn: r.range(-3.0, 3.0),
            wet: r.range(-1.0, 1.0).max(0.0),
            thick: r.range(0.0, 0.4),
            under: [0.12, 0.10, 0.08],
        })
        .collect();
    let mut bytes: Vec<u8> = Vec::with_capacity(N * 80);
    for a in &at {
        [a.p[0], a.p[1], a.p[2], a.rho, a.n[0], a.n[1], a.n[2], a.px, a.under[0], a.under[1], a.under[2], a.grain, a.broken, a.groomed, a.wind, a.turn, a.wet, a.thick, 0.0, 0.0].iter().for_each(|v| bytes.extend(v.to_ne_bytes()));
    }
    let v = card.run(&bytes, (N * 48) as u64);
    let (mut off, mut tilt, mut dark) = (0, 0, 0);
    for (a, g) in at.iter().zip(v.chunks_exact(12)) {
        let l = look(a);
        let d = (0..3).map(|k| (l.albedo[k] - g[k]).abs()).fold((l.rough - g[3]).abs().max((l.glint - g[11]).abs()).max((l.reach[0] / g[8] - 1.0).abs()), f32::max);
        off += usize::from(!(d < 0.003));
        tilt += usize::from(!((0..3).map(|k| (l.normal[k] - g[4 + k]).abs()).fold(0.0, f32::max) < 0.03));
        dark += usize::from(!((glint(a.p, [0.36, 0.8, 0.48], a.px, 1.0) - g[10]).abs() < 0.05));
    }
    println!("snow: colour off at {off} of {N}, normal off at {tilt}, sparks off at {dark}");
    assert!(off <= N / 100 && tilt <= N / 50 && dark <= N / 100);
}

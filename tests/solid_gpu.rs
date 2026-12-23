//! The shader's materials are the Rust ones: thousands of random points of every material, face
//! and state, looked at by both. Needs an adapter (`apt install mesa-vulkan-drivers` has one).
#![cfg(feature = "gpu")]
use matsynth::rng::Rng;
use matsynth::solid::{At, Face, Matter, SOLID_WGSL, look};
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

#[test]
fn the_shader_grows_the_same_materials() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).expect("adapter");
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).expect("device");
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(format!("{SOLID_WGSL}\n{MAIN}").into()) });
    let pipe = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: None, layout: None, module: &module, entry_point: Some("main"), compilation_options: Default::default(), cache: None });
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
        let input = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: &bytes, usage: wgpu::BufferUsages::STORAGE });
        let size = (N * 48) as u64;
        let buf = |usage| device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage, mapped_at_creation: false });
        let out = buf(wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC);
        let back = buf(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ);
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipe.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: input.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: out.as_entire_binding() }],
        });
        let mut enc = device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_pipeline(&pipe);
            pass.set_bind_group(0, &bind, &[]);
            pass.dispatch_workgroups(N.div_ceil(64) as u32, 1, 1);
        }
        enc.copy_buffer_to_buffer(&out, 0, &back, 0, size);
        queue.submit([enc.finish()]);
        back.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("map"));
        device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
        let data = back.slice(..).get_mapped_range().expect("mapped").to_vec();
        // vec3 albedo, pad, vec3 normal, rough, height -> 48 bytes with the struct's alignment
        let v: Vec<f32> = data.chunks_exact(4).map(|c| f32::from_ne_bytes([c[0], c[1], c[2], c[3]])).collect();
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

//! A drawing of two stones, baked. Needs an adapter (`apt install mesa-vulkan-drivers` has one).
#![cfg(feature = "gpu")]
use mapsynth::trace::{RAYS, Stone, Tracing};
use mapsynth::trace_gpu::Press;

const N: u32 = 512;

fn drawing() -> Tracing {
    let stone = |x: f32, y: f32| Stone { at: [x, y], rays: [0.11; RAYS], high: 0.012, lean: [0.0, 0.0], dome: 0.002, turn: [0.05, 0.05, 0.04], coarse: 0.4, rough: 0.5 };
    // the second lies over the edge of the picture
    let stones = vec![stone(0.25, 0.25), stone(0.49, 0.02)];
    Tracing { size: 0.5, stones, mesh: 16, face: vec![[180, 170, 160, 255]; 256], bed: vec![[110, 90, 60, 128]; 256], bed_high: 0.008, bed_turn: [0.05, 0.04, 0.03], bed_rough: 0.7, rugged: [0.002, 0.06] }
}

fn card() -> (wgpu::Device, wgpu::Queue) {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).expect("an adapter");
    let required_features = adapter.features() & wgpu::Features::TEXTURE_COMPRESSION_BC;
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { required_features, required_limits: adapter.limits(), ..Default::default() })).expect("a device")
}

/// The largest level, rows packed tight.
fn read(device: &wgpu::Device, queue: &wgpu::Queue, t: &wgpu::Texture) -> Vec<u8> {
    let (block, _) = t.format().block_dimensions();
    let row = t.width() / block * t.format().block_copy_size(None).expect("one plane");
    let (wide, rows) = (row.next_multiple_of(256), t.height() / block);
    let back = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: u64::from(wide * rows), usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
    let mut enc = device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(t.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &back, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(wide), rows_per_image: None } }, t.size());
    queue.submit([enc.finish()]);
    back.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("map"));
    device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
    let v = back.slice(..).get_mapped_range().expect("mapped");
    v.chunks_exact(wide as usize).flat_map(|r| r[..row as usize].to_vec()).collect()
}

#[test]
fn bakes_the_stones_where_they_lie_and_meets_itself() {
    let (device, queue) = card();
    let press = Press::new(&device);
    let t = drawing();
    let recipe = press.load(&device, &queue, &t);
    let [color, normal, rest] = press.plain(&device, &queue, &recipe, N).map(|t| read(&device, &queue, &t));
    let n = N as usize;
    let at = |x: usize, y: usize| (y % n) * n + x % n;
    let mean = |x: usize, y: usize, k: usize| (0..24 * 24).map(|i| f32::from(color[at(x + i % 24, y + i / 24) * 4 + k])).sum::<f32>() / 576.0;
    // stone, stone over the corner, bed
    for (x, y, want) in [(244, 244, [180, 170, 160]), (n - 22, 8, [180, 170, 160]), (150, 400, [110, 90, 60])] {
        for (k, w) in want.into_iter().enumerate() {
            assert!((mean(x, y, k) - w as f32).abs() < 22.0, "channel {k} at {x},{y}: {} for {w}", mean(x, y, k));
        }
    }
    // the edge is where the rays end, give or take what is chipped off
    for i in 0..n {
        let d = ((i as f32 + 0.5) / n as f32 - 0.5) * 0.5;
        let e = f32::from(color[at(i, 256) * 4 + 3]) / 255.0;
        if (d.abs() - 0.11).abs() > 0.002 && d.abs() < 0.17 {
            assert_eq!(e > 0.5, d.abs() < 0.11, "{d} from the middle: {e}");
        }
    }
    // stones stand over the bed
    assert!(rest[at(256, 256) * 4 + 2] > rest[at(160, 410) * 4 + 2] + 40);
    assert!(normal.chunks_exact(2).any(|v| v[0] < 90) && normal.chunks_exact(2).any(|v| v[0] > 166));
    // no seam: across the border texels differ no more than next to it
    let step = |x: usize| (0..n).map(|y| (0..3).map(|k| f32::from(color[at(x, y) * 4 + k].abs_diff(color[at(x + 1, y) * 4 + k]))).sum::<f32>()).sum::<f32>();
    let usual = (0..20).map(|i| step(n + i - 11)).sum::<f32>() / 20.0;
    assert!(step(n - 1) < usual * 1.3, "{} at the seam, {usual} beside it", step(n - 1));
}

#[test]
fn the_grain_is_even_and_meets_itself() {
    let (device, queue) = card();
    let press = Press::new(&device);
    let recipe = press.load(&device, &queue, &drawing());
    let maps = press.grain(&device, &queue, &recipe, 0.001, N);
    let [color, normal] = [0, 1].map(|i| read(&device, &queue, &maps.textures[i]));
    let bc = maps.textures[0].format().is_compressed();
    if !bc {
        return;
    }
    let side = (N / 4) as usize;
    let mut sum = [0.0f32; 4];
    let mut pic = vec![0.0f32; (N * N) as usize];
    for b in 0..side * side {
        let block = &color[b * 16..][..16];
        let (bed, stone) = (single(&block[..8]), colors(&block[8..]));
        for i in 0..16 {
            sum[3] += bed[i] / 255.0;
            (0..3).for_each(|k| sum[k] += (stone[i][k] / 255.0).powf(2.2));
            pic[(b / side * 4 + i / 4) * N as usize + b % side * 4 + i % 4] = stone[i][1];
        }
    }
    // a factor of 1 is stored as a half: the grain neither lightens nor darkens what it lies on
    assert!(sum.iter().all(|s| (s / (N * N) as f32 - 0.5).abs() < 0.05), "{:?}", sum.map(|s| s / (N * N) as f32));
    let n = N as usize;
    let step = |x: usize| (0..n).map(|y| (pic[y * n + x % n] - pic[y * n + (x + 1) % n]).abs()).sum::<f32>();
    let usual = (0..24).map(|i| step(n + i * 4 + 3)).sum::<f32>() / 24.0;
    assert!(step(n - 1) < usual * 1.4 && usual > n as f32, "{} at the seam, {usual} elsewhere", step(n - 1));
    let lean = |k: usize| (0..side * side).map(|b| single(&normal[b * 16 + k * 8..][..8]).iter().sum::<f32>() / 16.0).sum::<f32>() / (side * side) as f32;
    assert!((lean(0) - 127.5).abs() < 2.0 && (lean(1) - 127.5).abs() < 2.0, "{} {}", lean(0), lean(1));
}

/// A BC1 colour block, or the colour half of a BC3 one.
fn colors(b: &[u8]) -> [[f32; 3]; 16] {
    let ends = [0, 2].map(|i| u16::from_le_bytes([b[i], b[i + 1]]));
    let c = ends.map(|v| [f32::from(v >> 11) / 31.0, f32::from(v >> 5 & 63) / 63.0, f32::from(v & 31) / 31.0].map(|v| v * 255.0));
    let bits = u32::from_le_bytes([b[4], b[5], b[6], b[7]]);
    let share = [0.0, 1.0, 1.0 / 3.0, 2.0 / 3.0];
    std::array::from_fn(|i| std::array::from_fn(|k| c[0][k] + (c[1][k] - c[0][k]) * share[(bits >> (2 * i) & 3) as usize]))
}

/// One channel of a BC5 block, or the alpha of a BC3 one.
fn single(b: &[u8]) -> [f32; 16] {
    let (a, z) = (f32::from(b[0]), f32::from(b[1]));
    let bits = b[2..8].iter().rev().fold(0u64, |s, v| s << 8 | u64::from(*v));
    std::array::from_fn(|i| match (bits >> (3 * i) & 7) as f32 {
        0.0 => a,
        1.0 => z,
        k if b[0] > b[1] => a + (z - a) * (k - 1.0) / 7.0,
        6.0 => 0.0,
        7.0 => 255.0,
        k => a + (z - a) * (k - 1.0) / 5.0,
    })
}

#[test]
fn compresses_without_losing_the_picture() {
    let (device, queue) = card();
    if !device.features().contains(wgpu::Features::TEXTURE_COMPRESSION_BC) {
        return;
    }
    let press = Press::new(&device);
    let recipe = press.load(&device, &queue, &drawing());
    let plain = press.plain(&device, &queue, &recipe, N).map(|t| read(&device, &queue, &t));
    let maps = press.bake(&device, &queue, &recipe, N);
    // 20 bits a texel, and a third more for the smaller levels
    assert!((maps.bytes as f32 / (N * N) as f32 - 2.5 * 4.0 / 3.0).abs() < 0.01);
    let packed = maps.textures.each_ref().map(|t| read(&device, &queue, t));
    let mut off = [0.0f32; 7];
    let blocks = (N / 4) as usize;
    for b in 0..blocks * blocks {
        let [c, m, r] = [&packed[0][b * 16..][..16], &packed[1][b * 16..][..16], &packed[2][b * 8..][..8]];
        let (edge, color, right, down, rest) = (single(&c[..8]), colors(&c[8..]), single(&m[..8]), single(&m[8..]), colors(r));
        for i in 0..16 {
            let q = (b / blocks * 4 + i / 4) * N as usize + b % blocks * 4 + i % 4;
            let mut add = |k: usize, a: f32, b: u8| off[k] += (a - f32::from(b)).abs() / (N * N) as f32;
            (0..3).for_each(|k| add(0, color[i][k], plain[0][q * 4 + k]));
            add(1, edge[i], plain[0][q * 4 + 3]);
            add(2, right[i], plain[1][q * 2]);
            add(3, down[i], plain[1][q * 2 + 1]);
            (0..3).for_each(|k| add(4 + k, rest[i][k], plain[2][q * 4 + k]));
        }
    }
    println!("mean loss in steps of 255: colour {:.2}, edge {:.2}, normal {:.2} {:.2}, rough {:.2}, open {:.2}, height {:.2}", off[0], off[1], off[2], off[3], off[4], off[5], off[6]);
    assert!(off[0] < 15.0 && off[1] < 2.0 && off[2] < 2.0 && off[3] < 2.0 && off[4..].iter().all(|v| *v < 6.0), "{off:?}");
}

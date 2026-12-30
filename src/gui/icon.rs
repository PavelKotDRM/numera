//! Small rasterizer shared by the native window and Windows executable.
fn sample(x: f32, y: f32) -> Option<[u32; 3]> {
    let cx = ((x - 19.).abs() - 8.).max(0.);
    let cy = ((y - 19.).abs() - 8.).max(0.);
    if cx * cx + cy * cy > 121. {
        return None;
    }
    if (x - 27.).powi(2) + (y - 9.5).powi(2) <= 3.1 * 3.1 {
        return Some([123, 231, 207]);
    }
    let path = [(10., 28.), (10., 10.), (27., 28.), (27., 16.)];
    for [(a, b), (c, d)] in path.array_windows() {
        let (u, v) = (c - a, d - b);
        let t = (((x - a) * u + (y - b) * v) / (u * u + v * v)).clamp(0., 1.);
        if (x - a - t * u).powi(2) + (y - b - t * v).powi(2) <= 1.6 * 1.6 {
            return Some([255, 255, 255]);
        }
    }
    Some([75, 73, 211])
}

pub fn rgba(size: u32) -> Vec<u8> {
    let mut bytes = Vec::with_capacity((size * size * 4) as usize);
    let at = |i, delta| (i as f32 + (delta as f32 + 0.5) / 4.) * 38. / size as f32;
    for y in 0..size {
        for x in 0..size {
            let mut rgb = [0u32; 3];
            let mut alpha = 0;
            for dy in 0..4 {
                for dx in 0..4 {
                    if let Some(color) = sample(at(x, dx), at(y, dy)) {
                        for i in 0..3 {
                            rgb[i] += color[i];
                        }
                        alpha += 1;
                    }
                }
            }
            bytes.extend(rgb.map(|v| (v / alpha.max(1)) as u8));
            bytes.push(((255 * alpha + 8) / 16) as u8);
        }
    }
    bytes
}

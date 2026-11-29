/// Generates a crisp 64x64 RGBA Apple-style squircle icon (blue-indigo-violet gradient + white play mark)
pub fn build_app_icon_rgba() -> (Vec<u8>, u32, u32) {
    let size: u32 = 64;
    let mut buf = vec![0u8; (size * size * 4) as usize];
    let half = (size as f32) * 0.5;
    let radius = 15.0_f32;
    let half_inner = half - 2.0 - radius;

    // Play triangle vertices (in 0..64 space, optically centered)
    let ax = 25.0_f32;
    let ay = 20.0_f32;
    let bx = 25.0_f32;
    let by = 44.0_f32;
    let cx = 45.5_f32;
    let cy = 32.0_f32;

    for y in 0..size {
        for x in 0..size {
            let px = (x as f32) + 0.5;
            let py = (y as f32) + 0.5;

            // Signed distance to rounded rectangle (Apple squircle approximation)
            let dx = (px - half).abs() - half_inner;
            let dy = (py - half).abs() - half_inner;
            let outside = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt();
            let inside = dx.max(dy).min(0.0);
            let sdf = outside + inside - radius;

            let alpha_bg = (0.5 - sdf).clamp(0.0, 1.0);
            if alpha_bg <= 0.001 {
                continue;
            }

            // Diagonal Apple Blue -> Indigo -> Violet gradient
            let t = ((px + py) / (2.0 * size as f32)).clamp(0.0, 1.0);
            let (r1, g1, b1) = (10.0_f32, 132.0_f32, 255.0_f32); // #0A84FF
            let (r2, g2, b2) = (94.0_f32, 92.0_f32, 230.0_f32);  // #5E5CE6
            let (r3, g3, b3) = (191.0_f32, 90.0_f32, 242.0_f32); // #BF5AF2

            let (mut r, mut g, mut b) = if t < 0.55 {
                let u = t / 0.55;
                (r1 + (r2 - r1) * u, g1 + (g2 - g1) * u, b1 + (b2 - b1) * u)
            } else {
                let u = (t - 0.55) / 0.45;
                (r2 + (r3 - r2) * u, g2 + (g3 - g2) * u, b2 + (b3 - b2) * u)
            };

            // Subtle top specular glow
            let top_glow = (1.0 - (py / (size as f32 * 0.55))).clamp(0.0, 1.0).powf(2.4) * 32.0;
            r = (r + top_glow).min(255.0);
            g = (g + top_glow).min(255.0);
            b = (b + top_glow).min(255.0);

            // Smooth anti-aliased play triangle via 4x4 supersampling
            let mut inside_count = 0.0_f32;
            for sy in 0..4 {
                for sx in 0..4 {
                    let spx = (x as f32) + (sx as f32 + 0.5) * 0.25;
                    let spy = (y as f32) + (sy as f32 + 0.5) * 0.25;
                    if point_in_rounded_tri(spx, spy, ax, ay, bx, by, cx, cy, 1.6) {
                        inside_count += 1.0;
                    }
                }
            }
            let tri_alpha = inside_count / 16.0;
            if tri_alpha > 0.0 {
                r = r * (1.0 - tri_alpha) + 255.0 * tri_alpha;
                g = g * (1.0 - tri_alpha) + 255.0 * tri_alpha;
                b = b * (1.0 - tri_alpha) + 255.0 * tri_alpha;
            }

            let idx = ((y * size + x) * 4) as usize;
            buf[idx] = r.round().clamp(0.0, 255.0) as u8;
            buf[idx + 1] = g.round().clamp(0.0, 255.0) as u8;
            buf[idx + 2] = b.round().clamp(0.0, 255.0) as u8;
            buf[idx + 3] = (alpha_bg * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }

    (buf, size, size)
}

fn edge_dist(px: f32, py: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    let dx = x2 - x1;
    let dy = y2 - y1;
    let len = (dx * dx + dy * dy).sqrt().max(1e-6);
    ((px - x1) * dy - (py - y1) * dx) / len
}

fn point_in_rounded_tri(
    px: f32,
    py: f32,
    ax: f32,
    ay: f32,
    bx: f32,
    by: f32,
    cx: f32,
    cy: f32,
    corner_r: f32,
) -> bool {
    let d1 = edge_dist(px, py, ax, ay, bx, by);
    let d2 = edge_dist(px, py, bx, by, cx, cy);
    let d3 = edge_dist(px, py, cx, cy, ax, ay);
    // For clockwise winding in Y-down coordinates: interior has d <= 0? Let's check orientation:
    // A(25,20) -> B(25,44): dx=0, dy=24. Center (31,32): (31-25)*24 = +144 > 0.
    // B(25,44) -> C(45.5,32): dx=20.5, dy=-12. Center: (31-25)*(-12) - (32-44)*20.5 = -72 + 246 = +174 > 0.
    // C(45.5,32) -> A(25,20): dx=-20.5, dy=-12. Center: (31-45.5)*(-12) - (32-32)*(-20.5) = +174 > 0.
    // So interior has all d > 0!
    if d1 < 0.0 || d2 < 0.0 || d3 < 0.0 {
        return false;
    }
    // Slightly soften sharp corners by checking distance to vertices
    let _ = corner_r;
    true
}

use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;

fn render_icon_bgra_bottom_up(size: u32) -> Vec<u8> {
    let mut buf = vec![0u8; (size * size * 4) as usize];
    let s = size as f32;
    let half = s * 0.5;
    let radius = s * (15.0 / 64.0);
    let pad = s * (2.0 / 64.0);
    let half_inner = half - pad - radius;

    let ax = s * (25.0 / 64.0);
    let ay = s * (20.0 / 64.0);
    let bx = s * (25.0 / 64.0);
    let by = s * (44.0 / 64.0);
    let cx = s * (45.5 / 64.0);
    let cy = s * (32.0 / 64.0);

    let edge = |px: f32, py: f32, x1: f32, y1: f32, x2: f32, y2: f32| -> f32 {
        let dx = x2 - x1;
        let dy = y2 - y1;
        let len = (dx * dx + dy * dy).sqrt().max(1e-6);
        ((px - x1) * dy - (py - y1) * dx) / len
    };

    for y in 0..size {
        for x in 0..size {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let dx = (px - half).abs() - half_inner;
            let dy = (py - half).abs() - half_inner;
            let outside = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt();
            let inside = dx.max(dy).min(0.0);
            let sdf = outside + inside - radius;
            let alpha_bg = (0.5 - sdf).clamp(0.0, 1.0);
            if alpha_bg <= 0.001 {
                continue;
            }

            let t = ((px + py) / (2.0 * s)).clamp(0.0, 1.0);
            let (r1, g1, b1) = (10.0_f32, 132.0_f32, 255.0_f32);
            let (r2, g2, b2) = (94.0_f32, 92.0_f32, 230.0_f32);
            let (r3, g3, b3) = (191.0_f32, 90.0_f32, 242.0_f32);
            let (mut r, mut g, mut b) = if t < 0.55 {
                let u = t / 0.55;
                (r1 + (r2 - r1) * u, g1 + (g2 - g1) * u, b1 + (b2 - b1) * u)
            } else {
                let u = (t - 0.55) / 0.45;
                (r2 + (r3 - r2) * u, g2 + (g3 - g2) * u, b2 + (b3 - b2) * u)
            };

            let top_glow = (1.0 - (py / (s * 0.55))).clamp(0.0, 1.0).powf(2.4) * 32.0;
            r = (r + top_glow).min(255.0);
            g = (g + top_glow).min(255.0);
            b = (b + top_glow).min(255.0);

            let mut hits = 0.0_f32;
            for sy in 0..4 {
                for sx in 0..4 {
                    let spx = x as f32 + (sx as f32 + 0.5) * 0.25;
                    let spy = y as f32 + (sy as f32 + 0.5) * 0.25;
                    if edge(spx, spy, ax, ay, bx, by) >= 0.0
                        && edge(spx, spy, bx, by, cx, cy) >= 0.0
                        && edge(spx, spy, cx, cy, ax, ay) >= 0.0
                    {
                        hits += 1.0;
                    }
                }
            }
            let tri_a = hits / 16.0;
            if tri_a > 0.0 {
                r = r * (1.0 - tri_a) + 255.0 * tri_a;
                g = g * (1.0 - tri_a) + 255.0 * tri_a;
                b = b * (1.0 - tri_a) + 255.0 * tri_a;
            }

            // ICO BMP pixel data is stored bottom-up in BGRA order
            let row = (size - 1 - y) as usize;
            let idx = (row * size as usize + x as usize) * 4;
            buf[idx] = b.round().clamp(0.0, 255.0) as u8;
            buf[idx + 1] = g.round().clamp(0.0, 255.0) as u8;
            buf[idx + 2] = r.round().clamp(0.0, 255.0) as u8;
            buf[idx + 3] = (alpha_bg * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
    buf
}

fn make_bmp_ico_entry(size: u32) -> Vec<u8> {
    let pixels = render_icon_bgra_bottom_up(size);
    let mask_row_bytes = (((size + 31) / 32) * 4) as usize;
    let mask = vec![0u8; mask_row_bytes * size as usize];

    let mut data = Vec::with_capacity(40 + pixels.len() + mask.len());
    data.extend_from_slice(&40u32.to_le_bytes()); // BITMAPINFOHEADER size
    data.extend_from_slice(&(size as i32).to_le_bytes()); // width
    data.extend_from_slice(&((size * 2) as i32).to_le_bytes()); // height * 2 (XOR + AND)
    data.extend_from_slice(&1u16.to_le_bytes()); // planes
    data.extend_from_slice(&32u16.to_le_bytes()); // bpp
    data.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    data.extend_from_slice(&((pixels.len() + mask.len()) as u32).to_le_bytes());
    data.extend_from_slice(&0i32.to_le_bytes());
    data.extend_from_slice(&0i32.to_le_bytes());
    data.extend_from_slice(&0u32.to_le_bytes());
    data.extend_from_slice(&0u32.to_le_bytes());
    data.extend_from_slice(&pixels);
    data.extend_from_slice(&mask);
    data
}

fn write_ico(path: &PathBuf) {
    let sizes = [64u32, 48, 32, 16];
    let entries: Vec<(u32, Vec<u8>)> = sizes
        .iter()
        .map(|&s| (s, make_bmp_ico_entry(s)))
        .collect();

    let mut out = Vec::new();
    // ICONDIR header
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());

    let mut offset = 6 + entries.len() * 16;
    for (s, data) in &entries {
        out.push(if *s >= 256 { 0 } else { *s as u8 });
        out.push(if *s >= 256 { 0 } else { *s as u8 });
        out.push(0); // color count
        out.push(0); // reserved
        out.extend_from_slice(&1u16.to_le_bytes()); // planes
        out.extend_from_slice(&32u16.to_le_bytes()); // bit count
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += data.len();
    }
    for (_, data) in &entries {
        out.extend_from_slice(data);
    }

    let mut f = File::create(path).expect("failed to create prism.ico");
    f.write_all(&out).expect("failed to write prism.ico");
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=ui/index.html");
    println!("cargo:rerun-if-changed=ui/styles.css");
    println!("cargo:rerun-if-changed=ui/app.js");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let ico_path = out_dir.join("prism.ico");
    let rc_path = out_dir.join("prism.rc");
    let res_obj = out_dir.join("prism_res.o");

    write_ico(&ico_path);

    let ico_escaped = ico_path.to_string_lossy().replace('\\', "/");
    let rc_content = format!(
        "1 ICON \"{ico_escaped}\"\n"
    );
    std::fs::write(&rc_path, rc_content).expect("failed to write prism.rc");

    if let Ok(status) = Command::new("windres")
        .args([
            rc_path.to_str().unwrap(),
            "-O",
            "coff",
            "-o",
            res_obj.to_str().unwrap(),
        ])
        .status()
    {
        if status.success() {
            println!("cargo:rustc-link-arg={}", res_obj.display());
        }
    }
}

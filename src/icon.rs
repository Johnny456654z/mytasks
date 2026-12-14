//! The app icon, drawn in code so there is no image file to ship:
//! an indigo rounded square with a marigold check mark.
//! Shared by build.rs (exe icon) and main.rs (window + tray icon).

/// RGBA pixels, row-major, top row first.
pub fn rgba(size: u32) -> Vec<u8> {
    let s = size as f32;
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    let radius = s * 0.24;
    let stroke = (s * 0.11).max(1.6);
    // Check mark: short leg then long leg.
    let a = (s * 0.27, s * 0.52);
    let b = (s * 0.44, s * 0.68);
    let c = (s * 0.74, s * 0.34);
    for y in 0..size {
        for x in 0..size {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let bg_cov = coverage(-rounded_rect_sdf(px, py, s, radius));
            // Indigo, slightly lighter at the top for depth.
            let t = py / s;
            let bg = [lerp(0x2F, 0x1B, t), lerp(0x35, 0x1F, t), lerp(0x5E, 0x3B, t)];
            let d = seg_dist(px, py, a, b).min(seg_dist(px, py, b, c));
            let mark_cov = coverage(stroke / 2.0 - d) * bg_cov;
            let mark = [0xF2 as f32, 0xB8 as f32, 0x4B as f32];
            let mix = |i: usize| bg[i] * (1.0 - mark_cov) + mark[i] * mark_cov;
            out.extend_from_slice(&[
                mix(0) as u8,
                mix(1) as u8,
                mix(2) as u8,
                (bg_cov * 255.0) as u8,
            ]);
        }
    }
    out
}

fn lerp(a: u8, b: u8, t: f32) -> f32 {
    a as f32 + (b as f32 - a as f32) * t
}

fn coverage(signed: f32) -> f32 {
    (signed + 0.5).clamp(0.0, 1.0)
}

fn rounded_rect_sdf(px: f32, py: f32, s: f32, r: f32) -> f32 {
    let half = s / 2.0;
    let qx = (px - half).abs() - (half - r);
    let qy = (py - half).abs() - (half - r);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - r
}

fn seg_dist(px: f32, py: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (vx, vy) = (b.0 - a.0, b.1 - a.1);
    let (wx, wy) = (px - a.0, py - a.1);
    let t = ((wx * vx + wy * vy) / (vx * vx + vy * vy)).clamp(0.0, 1.0);
    let (dx, dy) = (wx - vx * t, wy - vy * t);
    (dx * dx + dy * dy).sqrt()
}

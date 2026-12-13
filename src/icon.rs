//! Programmatic dock crest. It uses the compass and sail geometry of the
//! journal, with optically simplified ticks and waves at small resolutions.
use anyhow::Result;
use std::f32::consts::TAU;
use std::path::Path;

fn shade(x: f32, y: f32, small: bool) -> [u8; 4] {
    let (a, b) = (x.abs(), y.abs());
    let d = ((a - 0.516).max(0.).powi(2) + (b - 0.516).max(0.).powi(2)).sqrt();
    if d > 0.345 {
        return [0; 4];
    }
    let r = (x * x + y * y).sqrt();
    let theta = x.atan2(-y).rem_euclid(TAU);
    let gold = [251, 186, 82, 255];
    let cream = [255, 237, 182, 255];
    let mut c = [
        (19. - 12. * y) as u8,
        (64. - 21. * y) as u8,
        (67. - 16. * y) as u8,
        255,
    ];
    if d > 0.326 {
        c = if y < 0. {
            [77, 117, 112, 255]
        } else {
            [13, 38, 47, 255]
        };
    }
    if r < 0.665 {
        c = [
            (29. - 13. * y) as u8,
            (87. - 24. * y) as u8,
            (89. - 20. * y) as u8,
            255,
        ];
        if y > 0.26 + 0.038 * (x * 13.).sin() {
            c = [42, 142, 146, 255];
        }
        if y > 0.38 + 0.037 * (x * 13. + 1.).sin() {
            c = [27, 101, 121, 255];
        }
        if y > 0.5 + 0.034 * (x * 13. + 2.).sin() {
            c = [18, 56, 81, 255];
        }
    }
    if (r - 0.668).abs() < if small { 0.036 } else { 0.018 } {
        c = gold;
    }
    let n = if small { 16. } else { 48. };
    let notch = (theta * n / TAU + 0.5).fract() - 0.5;
    let major = ((theta * n / TAU).round() as u32).is_multiple_of(if small { 4 } else { 6 });
    if notch.abs() < if major { 0.14 } else { 0.082 }
        && r > 0.635
        && r < if major { 0.769 } else { 0.704 }
    {
        c = gold;
    }
    // A brass, four-direction needle with a darker face on each blade.
    let (x, y) = (x * 0.971 - y * 0.239, y * 0.971 + x * 0.239);
    let (u, v) = (x.abs().min(y.abs()), x.abs().max(y.abs()));
    if v + 2.42 * u < 0.62 {
        c = if (x * y < 0.) ^ (x.abs() > y.abs()) {
            cream
        } else {
            gold
        };
    }
    if r < 0.114 {
        c = [15, 43, 53, 255];
    }
    if r < 0.06 {
        c = cream;
    }
    c
}
pub fn raster(side: u32) -> Vec<u8> {
    let mut pixels = Vec::with_capacity((side * side * 4) as usize);
    let samples = if side <= 128 { 4 } else { 2 };
    for y in 0..side {
        for x in 0..side {
            let mut sums = [0u32; 4];
            for i in 0..samples {
                for j in 0..samples {
                    let at =
                        |p, k| ((p * samples + k) as f32 + 0.5) / (samples * side) as f32 * 2. - 1.;
                    let px = shade(at(x, i), at(y, j), side <= 32);
                    for k in 0..4 {
                        sums[k] += px[k] as u32;
                    }
                }
            }
            let n = (sums[3] / 255).max(1);
            for sum in &sums[0..3] {
                pixels.push((sum / n) as u8);
            }
            pixels.push((sums[3] / (samples * samples)) as u8);
        }
    }
    pixels
}
pub fn mac_icons(path: &Path) -> Result<()> {
    std::fs::create_dir_all(path)?;
    for side in [16, 32, 128, 256, 512] {
        for (ratio, suffix) in [(1, ""), (2, "@2x")] {
            let name = format!("icon_{side}x{side}{suffix}.png");
            let px = side * ratio;
            crate::render::png(&path.join(name), px, px, &raster(px))?;
        }
    }
    Ok(())
}

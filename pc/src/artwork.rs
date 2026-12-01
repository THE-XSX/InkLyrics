use image::imageops::FilterType;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

pub struct ProcessedCover {
    pub rgb_410: Vec<u8>,
    pub accent: String,
    pub raw_hash: u64,
}

pub fn hash_raw_cover(bytes: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish().max(1)
}

pub fn process_cover_bytes(raw_bytes: &[u8]) -> Option<ProcessedCover> {
    let img = image::load_from_memory(raw_bytes).ok()?;
    let accent = extract_kaleido_accent(&img);
    let rgb_410 = img
        .resize_to_fill(410, 410, FilterType::Triangle)
        .to_rgb8()
        .into_raw();
    Some(ProcessedCover {
        rgb_410,
        accent,
        raw_hash: hash_raw_cover(raw_bytes),
    })
}

fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let rf = r as f32 / 255.0;
    let gf = g as f32 / 255.0;
    let bf = b as f32 / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let l = (max + min) * 0.5;
    let d = max - min;
    if d < 1e-5 {
        return (0.0, 0.0, l);
    }
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if (max - rf).abs() < 1e-5 {
        ((gf - bf) / d + if gf < bf { 6.0 } else { 0.0 }) * 60.0
    } else if (max - gf).abs() < 1e-5 {
        ((bf - rf) / d + 2.0) * 60.0
    } else {
        ((rf - gf) / d + 4.0) * 60.0
    };
    (h.rem_euclid(360.0), s, l)
}

pub fn extract_kaleido_accent(img: &image::DynamicImage) -> String {
    // Step 1: Shrink to 32x32 and filter invalid (too dark / too light / gray) pixels
    let thumb = img.resize_exact(32, 32, FilterType::Triangle).to_rgb8();
    let total_px = 32 * 32;
    let mut valid_count = 0usize;

    // Step 2: 36 hue buckets (10 deg each), weighted by S^2
    let mut bucket_weight = [0.0f32; 36];
    let mut bucket_sin = [0.0f32; 36];
    let mut bucket_cos = [0.0f32; 36];

    for px in thumb.pixels() {
        let (h, s, l) = rgb_to_hsl(px[0], px[1], px[2]);
        if l < 0.15 || l > 0.85 || s < 0.20 {
            continue;
        }
        valid_count += 1;
        let w = s * s;
        let idx = ((h / 10.0).floor() as usize).min(35);
        let rad = h.to_radians();
        bucket_weight[idx] += w;
        bucket_sin[idx] += w * rad.sin();
        bucket_cos[idx] += w * rad.cos();
    }

    // Fallback for monochrome / B&W covers (< 5% colored pixels)
    if valid_count * 20 < total_px {
        return "#000000".to_string();
    }

    let mut best_idx = 0usize;
    let mut best_w = -1.0f32;
    for i in 0..36 {
        if bucket_weight[i] > best_w {
            best_w = bucket_weight[i];
            best_idx = i;
        }
    }

    let mean_h = bucket_sin[best_idx]
        .atan2(bucket_cos[best_idx])
        .to_degrees()
        .rem_euclid(360.0);

    // Step 3 (Strategy B): Snap to Kaleido 3 calibrated matte print palette
    const PALETTE: &[(f32, &str)] = &[
        (2.0, "#B8292F"),   // 砖红
        (15.0, "#C8461E"),  // 焦糖橘红
        (34.0, "#B56214"),  // 赭石焦糖（避开亮黄）
        (95.0, "#527A1E"),  // 橄榄苔绿
        (172.0, "#0D6E63"), // 深松石墨绿
        (200.0, "#12638A"), // 孔雀青蓝
        (220.0, "#1B49A8"), // 深普鲁士钴蓝
        (268.0, "#563096"), // 靛青绛紫
        (325.0, "#9E2563"), // 梅子洋红
    ];

    let mut best_hex = "#000000";
    let mut best_dist = 999.0f32;
    for &(ph, hex) in PALETTE {
        let diff = (mean_h - ph).abs();
        let dist = diff.min(360.0 - diff);
        if dist < best_dist {
            best_dist = dist;
            best_hex = hex;
        }
    }
    best_hex.to_string()
}

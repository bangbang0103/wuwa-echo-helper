//! Fast perceptual difference hash (dHash64) for Layer-3 anchor probing.

use image::{imageops::FilterType, DynamicImage, GenericImageView};

/// Normalized `[0.0, 1.0]` region of interest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NormRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl NormRect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
}

/// Computes a 64-bit horizontal gradient difference hash (9x8 grayscale) over `roi`.
pub fn compute_dhash64(img: &DynamicImage, roi: NormRect) -> u64 {
    let (iw, ih) = img.dimensions();
    if iw == 0 || ih == 0 {
        return 0;
    }
    let x0 = ((roi.x.clamp(0.0, 1.0)) * iw as f32).round() as u32;
    let y0 = ((roi.y.clamp(0.0, 1.0)) * ih as f32).round() as u32;
    let cw = ((roi.w.clamp(0.01, 1.0)) * iw as f32).round().max(1.0) as u32;
    let ch = ((roi.h.clamp(0.01, 1.0)) * ih as f32).round().max(1.0) as u32;

    let x0 = x0.min(iw - 1);
    let y0 = y0.min(ih - 1);
    let cw = cw.min(iw - x0).max(1);
    let ch = ch.min(ih - y0).max(1);

    let cropped = img.crop_imm(x0, y0, cw, ch);
    let small = cropped.resize_exact(9, 8, FilterType::Triangle).to_luma8();

    let mut hash: u64 = 0;
    for row in 0..8u32 {
        for col in 0..8u32 {
            let left = small.get_pixel(col, row)[0];
            let right = small.get_pixel(col + 1, row)[0];
            if left > right {
                hash |= 1u64 << (row * 8 + col);
            }
        }
    }
    hash
}

/// Returns the Hamming distance between two 64-bit dHashes.
pub fn hamming_distance(a: u64, b: u64) -> u32 {
    (a ^ b).count_ones()
}

/// Triple-anchor probe (page title + right echo card + left enhance/character card) for `< 2ms` deduplication.
#[derive(Debug, Clone)]
pub struct AnchorProbe {
    pub title_roi: NormRect,
    pub card_roi: NormRect,
    pub left_card_roi: NormRect,
    pub threshold: u32,
    last_hashes: Option<(u64, u64, u64)>,
}

impl Default for AnchorProbe {
    fn default() -> Self {
        Self::new(3)
    }
}

impl AnchorProbe {
    pub fn new(threshold: u32) -> Self {
        Self {
            title_roi: NormRect::new(0.02, 0.02, 0.25, 0.08),
            card_roi: NormRect::new(0.65, 0.14, 0.30, 0.58),
            left_card_roi: NormRect::new(0.08, 0.12, 0.28, 0.45),
            threshold,
            last_hashes: None,
        }
    }

    pub fn reset(&mut self) {
        self.last_hashes = None;
    }

    /// Returns `true` if any anchor region changed by at least `threshold` bits.
    pub fn is_changed(&mut self, img: &DynamicImage) -> bool {
        let h_title = compute_dhash64(img, self.title_roi);
        let h_card = compute_dhash64(img, self.card_roi);
        let h_left = compute_dhash64(img, self.left_card_roi);
        let changed = match self.last_hashes {
            None => true,
            Some((prev_t, prev_c, prev_l)) => {
                hamming_distance(h_title, prev_t) >= self.threshold
                    || hamming_distance(h_card, prev_c) >= self.threshold
                    || hamming_distance(h_left, prev_l) >= self.threshold
            }
        };
        if changed {
            self.last_hashes = Some((h_title, h_card, h_left));
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    fn make_gradient_image(w: u32, h: u32, offset: u8) -> DynamicImage {
        let mut buf = RgbaImage::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let v = ((x * 255 / w.max(1)) as u8).wrapping_add(offset);
                buf.put_pixel(x, y, Rgba([v, v, v, 255]));
            }
        }
        DynamicImage::ImageRgba8(buf)
    }

    fn make_reverse_gradient_image(w: u32, h: u32) -> DynamicImage {
        let mut buf = RgbaImage::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let v = 255 - (x * 255 / w.max(1)) as u8;
                buf.put_pixel(x, y, Rgba([v, v, v, 255]));
            }
        }
        DynamicImage::ImageRgba8(buf)
    }

    #[test]
    fn dhash_identical_and_different() {
        let img1 = make_gradient_image(128, 72, 0);
        let img2 = make_gradient_image(128, 72, 0);
        let img3 = make_reverse_gradient_image(128, 72);

        let roi = NormRect::new(0.0, 0.0, 1.0, 1.0);
        let h1 = compute_dhash64(&img1, roi);
        let h2 = compute_dhash64(&img2, roi);
        let h3 = compute_dhash64(&img3, roi);

        assert_eq!(hamming_distance(h1, h2), 0);
        assert!(hamming_distance(h1, h3) > 20);
    }

    #[test]
    fn anchor_probe_detects_change_and_dedups() {
        let img1 = make_gradient_image(200, 120, 0);
        let img2 = make_reverse_gradient_image(200, 120);

        let mut probe = AnchorProbe::new(6);
        assert!(probe.is_changed(&img1));
        assert!(!probe.is_changed(&img1));
        assert!(probe.is_changed(&img2));
        assert!(!probe.is_changed(&img2));
        probe.reset();
        assert!(probe.is_changed(&img2));
    }
}

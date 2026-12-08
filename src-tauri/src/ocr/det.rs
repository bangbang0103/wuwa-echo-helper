use std::collections::VecDeque;

use anyhow::{Context, Result};
use image::{imageops::FilterType, DynamicImage, RgbImage};
use ort::{session::Session, value::Tensor};

use crate::types::BBox;

#[derive(Debug, Clone)]
pub struct DetProposal {
    pub bbox: BBox,
    pub score: f32,
}

/// PP-OCRv4 DBNet detector parameters (fallback detector when pure ROI crop + SVTR does not match).
pub struct DbNetConfig {
    pub limit_side_len: u32,
    pub thresh: f32,
    pub box_thresh: f32,
    pub unclip_ratio: f32,
    pub min_box_pixels: f32,
}

impl Default for DbNetConfig {
    fn default() -> Self {
        Self {
            limit_side_len: 736,
            thresh: 0.30,
            box_thresh: 0.50,
            unclip_ratio: 1.60,
            min_box_pixels: 8.0,
        }
    }
}

pub fn run_dbnet_detect(
    session: &mut Session,
    img: &DynamicImage,
    cfg: &DbNetConfig,
) -> Result<Vec<DetProposal>> {
    let orig_w = img.width();
    let orig_h = img.height();

    let scale = if orig_w >= orig_h {
        let h_scale = if orig_h > cfg.limit_side_len {
            cfg.limit_side_len as f32 / orig_h as f32
        } else {
            1.0
        };
        let w_cap = 2560.0 / orig_w as f32;
        h_scale.min(w_cap).min(1.0)
    } else {
        let max_h = 1280.0;
        if orig_h as f32 > max_h {
            max_h / orig_h as f32
        } else {
            1.0
        }
    };

    let resize_w = ((orig_w as f32 * scale / 32.0).round() as u32 * 32).clamp(32, 2560);
    let resize_h = ((orig_h as f32 * scale / 32.0).round() as u32 * 32).clamp(32, 1600);

    let resized: RgbImage = img
        .resize_exact(resize_w, resize_h, FilterType::Triangle)
        .to_rgb8();

    let hw = (resize_w * resize_h) as usize;
    let mut tensor_data = vec![0.0f32; 3 * hw];
    let mean = [0.485f32, 0.456, 0.406];
    let std = [0.229f32, 0.224, 0.225];

    let raw = resized.as_raw();
    for idx in 0..hw {
        let r = raw[idx * 3] as f32 / 255.0;
        let g = raw[idx * 3 + 1] as f32 / 255.0;
        let b = raw[idx * 3 + 2] as f32 / 255.0;

        tensor_data[idx] = (b - mean[0]) / std[0];
        tensor_data[hw + idx] = (g - mean[1]) / std[1];
        tensor_data[2 * hw + idx] = (r - mean[2]) / std[2];
    }

    let input_tensor = Tensor::from_array((
        [1usize, 3, resize_h as usize, resize_w as usize],
        tensor_data,
    ))
    .context("failed to build DBNet input tensor")?;

    let outputs = session
        .run(ort::inputs![input_tensor])
        .context("DBNet ONNX inference failed")?;

    let (shape, prob_map) = outputs[0]
        .try_extract_tensor::<f32>()
        .context("failed to extract DBNet probability map")?;

    let map_h = shape[shape.len() - 2] as usize;
    let map_w = shape[shape.len() - 1] as usize;

    let ratio_x = orig_w as f32 / map_w as f32;
    let ratio_y = orig_h as f32 / map_h as f32;

    let mut visited = vec![false; map_w * map_h];
    let mut queue: VecDeque<(usize, usize)> = VecDeque::new();
    let mut proposals = Vec::new();

    for y in 0..map_h {
        for x in 0..map_w {
            let idx = y * map_w + x;
            if visited[idx] || prob_map[idx] <= cfg.thresh {
                continue;
            }

            visited[idx] = true;
            queue.push_back((x, y));

            let mut min_x = x;
            let mut max_x = x;
            let mut min_y = y;
            let mut max_y = y;
            let mut area: usize = 0;
            let mut score_sum: f32 = 0.0;

            while let Some((cx, cy)) = queue.pop_front() {
                let cidx = cy * map_w + cx;
                area += 1;
                score_sum += prob_map[cidx];

                if cx < min_x {
                    min_x = cx;
                }
                if cx > max_x {
                    max_x = cx;
                }
                if cy < min_y {
                    min_y = cy;
                }
                if cy > max_y {
                    max_y = cy;
                }

                if cx > 0 {
                    let n = cidx - 1;
                    if !visited[n] && prob_map[n] > cfg.thresh {
                        visited[n] = true;
                        queue.push_back((cx - 1, cy));
                    }
                }
                if cx + 1 < map_w {
                    let n = cidx + 1;
                    if !visited[n] && prob_map[n] > cfg.thresh {
                        visited[n] = true;
                        queue.push_back((cx + 1, cy));
                    }
                }
                if cy > 0 {
                    let n = cidx - map_w;
                    if !visited[n] && prob_map[n] > cfg.thresh {
                        visited[n] = true;
                        queue.push_back((cx, cy - 1));
                    }
                }
                if cy + 1 < map_h {
                    let n = cidx + map_w;
                    if !visited[n] && prob_map[n] > cfg.thresh {
                        visited[n] = true;
                        queue.push_back((cx, cy + 1));
                    }
                }
            }

            if area < 6 {
                continue;
            }

            let mean_score = score_sum / area as f32;
            if mean_score < cfg.box_thresh {
                continue;
            }

            let bw = (max_x - min_x + 1) as f32;
            let bh = (max_y - min_y + 1) as f32;
            if bw < 2.0 || bh < 2.0 {
                continue;
            }

            let perimeter = 2.0 * (bw + bh);
            let expand = ((bw * bh) * (cfg.unclip_ratio - 1.0) / perimeter).max(1.5);
            let expand_x = expand * 1.35;
            let expand_y = expand * 1.15;

            let x0 = ((min_x as f32 - expand_x) * ratio_x).clamp(0.0, orig_w as f32 - 1.0);
            let y0 = ((min_y as f32 - expand_y) * ratio_y).clamp(0.0, orig_h as f32 - 1.0);
            let x1 = (((max_x + 1) as f32 + expand_x) * ratio_x).clamp(x0 + 1.0, orig_w as f32);
            let y1 = (((max_y + 1) as f32 + expand_y) * ratio_y).clamp(y0 + 1.0, orig_h as f32);

            let bbox = BBox { x0, y0, x1, y1 };
            if bbox.width() < cfg.min_box_pixels || bbox.height() < cfg.min_box_pixels {
                continue;
            }

            proposals.push(DetProposal {
                bbox,
                score: mean_score,
            });
        }
    }

    proposals.sort_by(|a, b| {
        a.bbox
            .y0
            .partial_cmp(&b.bbox.y0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                a.bbox
                    .x0
                    .partial_cmp(&b.bbox.x0)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });

    Ok(proposals)
}

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use image::{imageops::FilterType, DynamicImage};
use ort::{session::Session, value::Tensor};

use crate::types::BBox;

#[derive(Debug, Clone)]
pub struct RecOutput {
    pub text: String,
    pub confidence: f32,
}

/// Loads official PaddleOCR `ppocr_keys_v1.txt` dictionary.
/// Index 0 is CTC blank; indices 1..=N are dictionary lines; N+1 is trailing space character.
pub fn load_charset(path: &Path) -> Result<Vec<String>> {
    let content = fs::read_to_string(path)
        .with_context(|| format!("failed to read charset file {}", path.display()))?;
    let mut dict = Vec::with_capacity(6700);
    dict.push(String::new()); // index 0 = CTC blank
    for line in content.lines() {
        dict.push(line.to_string());
    }
    dict.push(" ".to_string()); // PaddleOCR v4 appends space at the end
    Ok(dict)
}

/// Recognizes multiple cropped text boxes in aspect-sorted mini-batches using PP-OCRv4 SVTR.
pub fn run_svtr_rec_batch(
    session: &mut Session,
    img: &DynamicImage,
    bboxes: &[BBox],
    charset: &[String],
    batch_size: usize,
) -> Result<Vec<RecOutput>> {
    if bboxes.is_empty() {
        return Ok(Vec::new());
    }

    let orig_w = img.width();
    let orig_h = img.height();
    let target_h: u32 = 48;

    let mut order: Vec<(usize, u32)> = bboxes
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let cw = (b.width().ceil() as u32).max(1);
            let ch = (b.height().ceil() as u32).max(1);
            let tw = ((target_h as f32 * (cw as f32 / ch as f32)).ceil() as u32).clamp(16, 960);
            (i, tw)
        })
        .collect();
    order.sort_by_key(|&(_, tw)| tw);

    let mut results: Vec<Option<RecOutput>> = (0..bboxes.len()).map(|_| None).collect();

    for chunk in order.chunks(batch_size.max(1)) {
        let bs = chunk.len();
        let max_w = chunk
            .iter()
            .map(|&(_, tw)| tw)
            .max()
            .unwrap_or(32)
            .max(16);
        let plane = (target_h * max_w) as usize;
        let sample_stride = 3 * plane;
        let mut batch_data = vec![0.0f32; bs * sample_stride];

        for (bi, &(orig_idx, tw)) in chunk.iter().enumerate() {
            let bbox = &bboxes[orig_idx];
            let x0 = (bbox.x0.floor() as i32).clamp(0, orig_w as i32 - 1) as u32;
            let y0 = (bbox.y0.floor() as i32).clamp(0, orig_h as i32 - 1) as u32;
            let x1 = (bbox.x1.ceil() as i32).clamp(x0 as i32 + 1, orig_w as i32) as u32;
            let y1 = (bbox.y1.ceil() as i32).clamp(y0 as i32 + 1, orig_h as i32) as u32;

            let cw = (x1 - x0).max(1);
            let ch = (y1 - y0).max(1);
            let resized = img
                .crop_imm(x0, y0, cw, ch)
                .resize_exact(tw, target_h, FilterType::Triangle)
                .to_rgb8();

            let raw = resized.as_raw();
            let base = bi * sample_stride;

            for y in 0..target_h as usize {
                for x in 0..tw as usize {
                    let src_idx = (y * tw as usize + x) * 3;
                    let dst_idx = y * max_w as usize + x;
                    let r = raw[src_idx] as f32 / 255.0;
                    let g = raw[src_idx + 1] as f32 / 255.0;
                    let b = raw[src_idx + 2] as f32 / 255.0;

                    batch_data[base + dst_idx] = (b - 0.5) / 0.5;
                    batch_data[base + plane + dst_idx] = (g - 0.5) / 0.5;
                    batch_data[base + 2 * plane + dst_idx] = (r - 0.5) / 0.5;
                }
            }
        }

        let input_tensor =
            Tensor::from_array(([bs, 3, target_h as usize, max_w as usize], batch_data))
                .context("failed to build batched SVTR input tensor")?;

        let outputs = session
            .run(ort::inputs![input_tensor])
            .context("batched SVTR ONNX inference failed")?;

        let (shape, logits) = outputs[0]
            .try_extract_tensor::<f32>()
            .context("failed to extract batched SVTR output tensor")?;

        let seq_len = shape[1] as usize;
        let num_classes = shape[2] as usize;
        let seq_stride = seq_len * num_classes;

        for (bi, &(orig_idx, _)) in chunk.iter().enumerate() {
            let sample_logits = &logits[bi * seq_stride..(bi + 1) * seq_stride];
            let mut text = String::new();
            let mut prev_idx: usize = 0;
            let mut prob_sum: f32 = 0.0;
            let mut char_count: usize = 0;

            for t in 0..seq_len {
                let row = &sample_logits[t * num_classes..(t + 1) * num_classes];
                let mut best_idx = 0usize;
                let mut best_val = f32::NEG_INFINITY;
                for (c, &v) in row.iter().enumerate() {
                    if v > best_val {
                        best_val = v;
                        best_idx = c;
                    }
                }

                if best_idx != 0 && best_idx != prev_idx {
                    if let Some(ch_str) = charset.get(best_idx) {
                        text.push_str(ch_str);
                        prob_sum += best_val.clamp(0.0, 1.0);
                        char_count += 1;
                    }
                }
                prev_idx = best_idx;
            }

            let confidence = if char_count > 0 {
                prob_sum / char_count as f32
            } else {
                0.0
            };

            results[orig_idx] = Some(RecOutput {
                text: text.trim().to_string(),
                confidence,
            });
        }
    }

    Ok(results
        .into_iter()
        .map(|opt| {
            opt.unwrap_or(RecOutput {
                text: String::new(),
                confidence: 0.0,
            })
        })
        .collect())
}

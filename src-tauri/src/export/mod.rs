use std::fs;
use std::path::{Path, PathBuf};

use ab_glyph::{point, Font, FontRef, FontVec, PxScale, ScaleFont};
use anyhow::{Context, Result};
use image::{imageops::FilterType, Rgba, RgbaImage};

use crate::assets::AssetIndex;
use crate::db::GameDatabase;
use crate::ui::state::RosterCharacterCard;

// ============================================================
// 画布与调色板（与 src/styles/theme.css 同源）
// ============================================================

const CANVAS_W: u32 = 1280;
const CANVAS_H: u32 = 760;

/// 暗色曜石底色 `#0E131C`
const C_BG: Rgba<u8> = Rgba([0x0E, 0x13, 0x1C, 0xFF]);
/// 卡片底色 `#171C25`
const C_CARD: Rgba<u8> = Rgba([0x17, 0x1C, 0x25, 0xFF]);
/// 描边 `#3E484F`
const C_BORDER: Rgba<u8> = Rgba([0x3E, 0x48, 0x4F, 0xFF]);
/// 冰蓝强调 `#8ED5FF`
const C_CYAN: Rgba<u8> = Rgba([0x8E, 0xD5, 0xFF, 0xFF]);
/// 鎏金强调 `#E4C372`
const C_GOLD: Rgba<u8> = Rgba([0xE4, 0xC3, 0x72, 0xFF]);

const C_TEXT: Rgba<u8> = Rgba([0xDE, 0xE2, 0xEF, 0xFF]);
const C_MUTED: Rgba<u8> = Rgba([0x87, 0x92, 0x9A, 0xFF]);
const C_SECONDARY: Rgba<u8> = Rgba([0xBD, 0xC8, 0xD1, 0xFF]);
const C_TRACK: Rgba<u8> = Rgba([0x25, 0x2A, 0x34, 0xFF]);
const C_SUCCESS: Rgba<u8> = Rgba([0x34, 0xD3, 0x99, 0xFF]);
const C_WARNING: Rgba<u8> = Rgba([0xFB, 0xBF, 0x24, 0xFF]);
const C_DANGER: Rgba<u8> = Rgba([0xF8, 0x71, 0x71, 0xFF]);

// 副词条档位配色
const C_TIER_GOLD: Rgba<u8> = Rgba([0xE4, 0xC3, 0x72, 0xFF]); // 7–8 档
const C_TIER_PURPLE: Rgba<u8> = Rgba([0xA7, 0x8B, 0xFA, 0xFF]); // 5–6 档
const C_TIER_CYAN: Rgba<u8> = Rgba([0x38, 0xBD, 0xF8, 0xFF]); // 4 档
const C_TIER_SLATE: Rgba<u8> = Rgba([0x64, 0x74, 0x8B, 0xFF]); // 1–3 档

// ============================================================
// 字体探测（系统 CJK 字体，支持 .ttc 字体集）
// ============================================================

/// 字体探测顺序：macOS → Windows → Linux 兜底。第二项为 `.ttc` 字体集内的 face index。
const FONT_CANDIDATES: &[(&str, u32)] = &[
    ("/System/Library/Fonts/STHeiti Medium.ttc", 0),
    ("/System/Library/Fonts/Hiragino Sans GB.ttc", 0),
    ("/System/Library/Fonts/PingFang.ttc", 0),
    ("/System/Library/Fonts/Supplemental/Arial Unicode.ttf", 0),
    (r"C:\Windows\Fonts\msyh.ttc", 0),
    // Linux 兜底（不影响 macOS / Windows 优先级）
    ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 0),
    ("/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc", 0),
];

/// 极简文本渲染器：探测到字体就画字，探测不到就静默跳过（只画几何与图片）。
struct FontKit {
    font: Option<FontVec>,
}

impl FontKit {
    fn load() -> Self {
        for (path, index) in FONT_CANDIDATES {
            let Ok(bytes) = fs::read(path) else {
                continue;
            };
            // `.ttc` 是字体集：必须显式指定 face index，先用 FontRef 校验该 face 可解析。
            if FontRef::try_from_slice_and_index(&bytes, *index).is_err() {
                continue;
            }
            if let Ok(font) = FontVec::try_from_vec_and_index(bytes, *index) {
                return Self { font: Some(font) };
            }
        }
        Self { font: None }
    }

    /// 文本像素宽度（字体缺失时返回 0，调用方布局仍可继续）。
    fn width(&self, size: f32, text: &str) -> f32 {
        let Some(font) = self.font.as_ref() else {
            return 0.0;
        };
        let scaled = font.as_scaled(PxScale::from(size));
        text.chars()
            .map(|ch| scaled.h_advance(font.glyph_id(ch)))
            .sum()
    }

    /// 按左上角坐标绘制一行文本，返回绘制宽度。
    ///
    /// `bold` 通过 1px 偏移二次叠印模拟半粗体（`ab_glyph` 只做字形轮廓，不提供字重）。
    fn draw(
        &self,
        canvas: &mut Canvas,
        x: f32,
        top: f32,
        size: f32,
        color: Rgba<u8>,
        text: &str,
        bold: bool,
    ) -> f32 {
        let Some(font) = self.font.as_ref() else {
            return 0.0;
        };
        let scale = PxScale::from(size);
        let scaled = font.as_scaled(scale);
        let baseline = top + scaled.ascent();
        let mut pen = x;

        for ch in text.chars() {
            if ch == '\n' {
                continue;
            }
            let glyph_id = font.glyph_id(ch);
            let glyph = glyph_id.with_scale_and_position(scale, point(pen, baseline));
            if let Some(outlined) = font.outline_glyph(glyph) {
                let bounds = outlined.px_bounds();
                let origin_x = bounds.min.x.floor() as i32;
                let origin_y = bounds.min.y.floor() as i32;
                outlined.draw(|gx, gy, coverage| {
                    let px = origin_x + gx as i32;
                    let py = origin_y + gy as i32;
                    canvas.blend(px, py, color, coverage);
                    if bold {
                        canvas.blend(px + 1, py, color, coverage * 0.9);
                    }
                });
            }
            pen += scaled.h_advance(glyph_id);
        }
        pen - x
    }

    fn draw_right(
        &self,
        canvas: &mut Canvas,
        right_x: f32,
        top: f32,
        size: f32,
        color: Rgba<u8>,
        text: &str,
        bold: bool,
    ) -> f32 {
        let width = self.width(size, text);
        self.draw(canvas, right_x - width, top, size, color, text, bold);
        width
    }

    fn draw_center(
        &self,
        canvas: &mut Canvas,
        center_x: f32,
        top: f32,
        size: f32,
        color: Rgba<u8>,
        text: &str,
        bold: bool,
    ) -> f32 {
        let width = self.width(size, text);
        self.draw(canvas, center_x - width * 0.5, top, size, color, text, bold);
        width
    }

    /// 超宽文本截断为 `……`（按实际字形宽度而非字符数）。
    fn truncate(&self, size: f32, text: &str, max_width: f32) -> String {
        if max_width <= 0.0 || self.width(size, text) <= max_width {
            return text.to_string();
        }
        let ellipsis_width = self.width(size, "…");
        let budget = (max_width - ellipsis_width).max(0.0);
        let mut out = String::new();
        let mut used = 0.0;
        for ch in text.chars() {
            let ch_width = self.width(size, &ch.to_string());
            if used + ch_width > budget {
                break;
            }
            out.push(ch);
            used += ch_width;
        }
        out.push('…');
        out
    }
}

// ============================================================
// 画布：RGBA8 像素合成 + 圆角矩形 / 描边 / 图像 cover 合成
// ============================================================

struct Canvas {
    img: RgbaImage,
}

impl Canvas {
    fn new(width: u32, height: u32, background: Rgba<u8>) -> Self {
        Self {
            img: RgbaImage::from_pixel(width, height, background),
        }
    }

    /// Alpha 混合单像素（越界自动忽略）。
    fn blend(&mut self, x: i32, y: i32, color: Rgba<u8>, alpha: f32) {
        if x < 0 || y < 0 {
            return;
        }
        let (x, y) = (x as u32, y as u32);
        if x >= self.img.width() || y >= self.img.height() {
            return;
        }
        let alpha = (alpha * (color[3] as f32 / 255.0)).clamp(0.0, 1.0);
        if alpha <= 0.0001 {
            return;
        }
        let pixel = self.img.get_pixel_mut(x, y);
        for channel in 0..3 {
            pixel[channel] = (pixel[channel] as f32 * (1.0 - alpha) + color[channel] as f32 * alpha)
                .round()
                .clamp(0.0, 255.0) as u8;
        }
        pixel[3] = 255;
    }

    /// 圆角填充矩形（含 1 次采样抗锯齿的圆角过渡）。
    fn fill_round(
        &mut self,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        radius: f32,
        color: Rgba<u8>,
    ) {
        let radius = radius.min(width * 0.5).min(height * 0.5).max(0.0);
        let x0 = x.floor().max(0.0) as i32;
        let y0 = y.floor().max(0.0) as i32;
        let x1 = (x + width).ceil() as i32;
        let y1 = (y + height).ceil() as i32;
        for py in y0..y1.max(y0) {
            for px in x0..x1.max(x0) {
                let coverage = round_coverage(
                    px as f32 + 0.5,
                    py as f32 + 0.5,
                    x,
                    y,
                    width,
                    height,
                    radius,
                );
                if coverage > 0.0 {
                    self.blend(px, py, color, coverage);
                }
            }
        }
    }

    /// 圆角矩形描边。
    fn stroke_round(
        &mut self,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        radius: f32,
        thickness: f32,
        color: Rgba<u8>,
    ) {
        let radius = radius.min(width * 0.5).min(height * 0.5).max(0.0);
        let x0 = x.floor().max(0.0) as i32;
        let y0 = y.floor().max(0.0) as i32;
        let x1 = (x + width).ceil() as i32;
        let y1 = (y + height).ceil() as i32;
        let inner_w = (width - thickness * 2.0).max(0.0);
        let inner_h = (height - thickness * 2.0).max(0.0);
        let inner_radius = (radius - thickness).max(0.0);
        for py in y0..y1.max(y0) {
            for px in x0..x1.max(x0) {
                let cx = px as f32 + 0.5;
                let cy = py as f32 + 0.5;
                let outer = round_coverage(cx, cy, x, y, width, height, radius);
                let inner = round_coverage(
                    cx,
                    cy,
                    x + thickness,
                    y + thickness,
                    inner_w,
                    inner_h,
                    inner_radius,
                );
                let coverage = (outer - inner).clamp(0.0, 1.0);
                if coverage > 0.0 {
                    self.blend(px, py, color, coverage);
                }
            }
        }
    }

    fn hline(&mut self, x0: f32, x1: f32, y: f32, color: Rgba<u8>, alpha: f32) {
        let start = x0.floor().max(0.0) as i32;
        let end = x1.ceil() as i32;
        let py = y.floor() as i32;
        for px in start..end.max(start) {
            self.blend(px, py, color, alpha);
        }
    }

    /// 图像 cover 合成进圆角框（等比缩放 + 居中裁剪 + 圆角遮罩）。
    fn draw_image_cover(
        &mut self,
        source: &RgbaImage,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        radius: f32,
    ) {
        let (w, h) = (
            width.round().max(1.0) as u32,
            height.round().max(1.0) as u32,
        );
        let src_w = source.width().max(1) as f32;
        let src_h = source.height().max(1) as f32;
        let scale = (w as f32 / src_w).max(h as f32 / src_h);
        let scaled_w = ((src_w * scale).ceil() as u32).max(w);
        let scaled_h = ((src_h * scale).ceil() as u32).max(h);
        let resized = image::imageops::resize(source, scaled_w, scaled_h, FilterType::Lanczos3);
        let offset_x = (scaled_w - w) / 2;
        let offset_y = (scaled_h - h) / 2;
        let cropped = image::imageops::crop_imm(&resized, offset_x, offset_y, w, h).to_image();

        for py in 0..h {
            for px in 0..w {
                let coverage = round_coverage(
                    px as f32 + 0.5,
                    py as f32 + 0.5,
                    0.0,
                    0.0,
                    w as f32,
                    h as f32,
                    radius,
                );
                if coverage <= 0.0 {
                    continue;
                }
                let pixel = cropped.get_pixel(px, py);
                let alpha = (pixel[3] as f32 / 255.0) * coverage;
                if alpha <= 0.001 {
                    continue;
                }
                self.blend(
                    x.round() as i32 + px as i32,
                    y.round() as i32 + py as i32,
                    Rgba([pixel[0], pixel[1], pixel[2], 0xFF]),
                    alpha,
                );
            }
        }
    }
}

/// 圆角矩形覆盖率（像素中心在矩形内的判定 + 圆角圆盘判定）。
fn round_coverage(px: f32, py: f32, x: f32, y: f32, width: f32, height: f32, radius: f32) -> f32 {
    if width <= 0.0 || height <= 0.0 {
        return 0.0;
    }
    if px < x || py < y || px > x + width || py > y + height {
        return 0.0;
    }
    let radius = radius.min(width * 0.5).min(height * 0.5).max(0.0);
    if radius <= 0.0 {
        return 1.0;
    }
    let corners = [
        (x + radius, y + radius, px < x + radius && py < y + radius),
        (
            x + width - radius,
            y + radius,
            px > x + width - radius && py < y + radius,
        ),
        (
            x + radius,
            y + height - radius,
            px < x + radius && py > y + height - radius,
        ),
        (
            x + width - radius,
            y + height - radius,
            px > x + width - radius && py > y + height - radius,
        ),
    ];
    for (center_x, center_y, in_corner) in corners {
        if in_corner {
            let dx = px - center_x;
            let dy = py - center_y;
            let distance = (dx * dx + dy * dy).sqrt();
            // 1px 过渡带做软边
            return ((radius + 0.5 - distance) / 1.0).clamp(0.0, 1.0);
        }
    }
    1.0
}

// ============================================================
// 公共 API
// ============================================================

/// 把一张角色练度卡渲染成离线 PNG（`1280 × 760`），返回实际写入的路径。
pub fn export_character_card_png(
    db: &GameDatabase,
    assets: &AssetIndex,
    card: &RosterCharacterCard,
    out_path: &Path,
) -> Result<PathBuf> {
    let mut canvas = Canvas::new(CANVAS_W, CANVAS_H, C_BG);
    let font = FontKit::load();

    draw_hero(&mut canvas, &font, db, assets, card);
    draw_echo_cards(&mut canvas, &font, db, assets, card);
    draw_footer(&mut canvas, &font);

    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .with_context(|| format!("failed to create export dir {}", parent.display()))?;
        }
    }
    canvas
        .img
        .save(out_path)
        .with_context(|| format!("failed to save character card PNG {}", out_path.display()))?;

    Ok(out_path.to_path_buf())
}

// ============================================================
// Hero 区：立绘 + 角色信息 + 总分 / 评级 / 实战面板
// ============================================================

const HERO_X: f32 = 24.0;
const HERO_Y: f32 = 20.0;
const HERO_W: f32 = 1232.0;
const HERO_H: f32 = 240.0;

fn draw_hero(
    canvas: &mut Canvas,
    font: &FontKit,
    db: &GameDatabase,
    assets: &AssetIndex,
    card: &RosterCharacterCard,
) {
    // 卡片底 + 描边
    canvas.fill_round(HERO_X, HERO_Y, HERO_W, HERO_H, 14.0, C_CARD);
    canvas.stroke_round(HERO_X, HERO_Y, HERO_W, HERO_H, 14.0, 1.0, C_BORDER);

    // 顶部装饰线（冰蓝 → 透明的细线）
    canvas.hline(
        HERO_X + 20.0,
        HERO_X + HERO_W - 20.0,
        HERO_Y + 0.5,
        C_CYAN,
        0.35,
    );

    // ---------- 左：立绘（portrait → circle → avatar 依次降级） ----------
    let portrait_box = (HERO_X + 16.0, HERO_Y + 14.0, 176.0, 208.0);
    let portrait_path = assets
        .character_portrait(db, &card.character_id)
        .or_else(|| assets.character_circle(db, &card.character_id))
        .or_else(|| assets.character_avatar(db, &card.character_id));

    if let Some(path) = portrait_path {
        if let Some(image) = load_rgba(&path) {
            canvas.draw_image_cover(
                &image,
                portrait_box.0,
                portrait_box.1,
                portrait_box.2,
                portrait_box.3,
                12.0,
            );
        } else {
            draw_placeholder(canvas, font, portrait_box, &card.name);
        }
    } else {
        draw_placeholder(canvas, font, portrait_box, &card.name);
    }
    canvas.stroke_round(
        portrait_box.0,
        portrait_box.1,
        portrait_box.2,
        portrait_box.3,
        12.0,
        1.0,
        C_BORDER,
    );

    // ---------- 中：角色名 / 属性图标 / 共鸣链 / 武器 ----------
    let text_x = portrait_box.0 + portrait_box.2 + 22.0;
    let icon_y = HERO_Y + 22.0;

    // 属性图标
    if let Some(path) = assets.element_icon(&card.element) {
        if let Some(icon) = load_rgba(&path) {
            canvas.draw_image_cover(&icon, text_x, icon_y - 2.0, 24.0, 24.0, 6.0);
        }
    }

    let name_x = text_x + 34.0;
    let name = font.truncate(34.0, &card.name, 420.0);
    font.draw(canvas, name_x, HERO_Y + 8.0, 34.0, C_TEXT, &name, true);

    // 属性 chip + 共鸣链 chip
    let mut chip_x = name_x;
    chip_x += draw_chip(
        canvas,
        font,
        chip_x,
        HERO_Y + 56.0,
        &card.element,
        12.0,
        C_CYAN,
        0.14,
    );
    chip_x += 8.0;
    let sequence_text = format!("S{} 共鸣链", card.sequence);
    draw_chip(
        canvas,
        font,
        chip_x,
        HERO_Y + 56.0,
        &sequence_text,
        12.0,
        C_GOLD,
        0.14,
    );

    // 武器行
    let weapon_y = HERO_Y + 98.0;
    let mut weapon_x = text_x;
    if let Some(path) = assets.weapon_icon(db, &card.weapon_name) {
        if let Some(icon) = load_rgba(&path) {
            canvas.draw_image_cover(&icon, weapon_x, weapon_y, 22.0, 22.0, 5.0);
        }
    }
    weapon_x += 32.0;
    let weapon_name = font.truncate(17.0, &card.weapon_name, 220.0);
    let weapon_width = font.draw(
        canvas,
        weapon_x,
        weapon_y - 4.0,
        17.0,
        C_SECONDARY,
        &weapon_name,
        false,
    );
    draw_chip(
        canvas,
        font,
        weapon_x + weapon_width + 8.0,
        weapon_y + 1.0,
        &format!("{}阶", card.weapon_rank.max(1)),
        11.0,
        C_CYAN,
        0.12,
    );

    // 汇总行：有效词条 / 声骸数量 / 平均评级
    let summary = format!(
        "有效词条 {} · 声骸 {}/5 · 平均评级 {}",
        card.effective_rolls,
        card.slots.len().min(5),
        card.avg_grade
    );
    font.draw(
        canvas,
        text_x,
        HERO_Y + 138.0,
        13.0,
        C_MUTED,
        &summary,
        false,
    );

    // 实战面板提示（暴击溢出 / 效率达标）
    let mut notes: Vec<(String, Rgba<u8>)> = Vec::new();
    if card.crit_rate_pct > 100.0 {
        notes.push((
            format!("暴击溢出 {:.1}%", card.crit_rate_pct - 100.0),
            C_WARNING,
        ));
    } else {
        notes.push((
            format!("暴击未溢出（{:.1}%）", card.crit_rate_pct),
            C_SUCCESS,
        ));
    }
    if card.er_pct + 0.05 >= card.target_er_pct {
        notes.push((
            format!("效率达标（目标 {:.0}%）", card.target_er_pct),
            C_SUCCESS,
        ));
    } else {
        notes.push((
            format!(
                "效率缺口 {:.1}%（目标 {:.0}%）",
                card.target_er_pct - card.er_pct,
                card.target_er_pct
            ),
            C_WARNING,
        ));
    }
    let mut note_x = text_x;
    for (text, color) in &notes {
        note_x += draw_chip(
            canvas,
            font,
            note_x,
            HERO_Y + 166.0,
            text,
            11.0,
            *color,
            0.12,
        ) + 8.0;
    }

    // 左栏底部说明
    font.draw(
        canvas,
        text_x,
        HERO_Y + 204.0,
        11.0,
        C_MUTED,
        "WUWA ECHO HELPER · 离线练度档案 · 未上传任何数据",
        false,
    );

    // ---------- 右：总分 / 评级 / 双暴与效率 ----------
    let right_x = HERO_X + HERO_W - 20.0; // 1236

    let score_text = format!("{:.1}", card.total_score);
    font.draw_right(
        canvas,
        right_x,
        HERO_Y + 8.0,
        64.0,
        C_GOLD,
        &score_text,
        true,
    );

    // 评级徽章
    let grade = card.avg_grade.clone();
    let grade_color = grade_color(&grade);
    let badge_w = font.width(20.0, &grade) + 26.0;
    canvas.fill_round(
        right_x - badge_w,
        HERO_Y + 80.0,
        badge_w,
        30.0,
        8.0,
        grade_color.opacity(0.16),
    );
    canvas.stroke_round(
        right_x - badge_w,
        HERO_Y + 80.0,
        badge_w,
        30.0,
        8.0,
        1.0,
        grade_color.opacity(0.55),
    );
    font.draw_center(
        canvas,
        right_x - badge_w * 0.5,
        HERO_Y + 84.0,
        20.0,
        grade_color,
        &grade,
        true,
    );

    // 分隔线
    canvas.hline(right_x - 420.0, right_x, HERO_Y + 122.0, C_BORDER, 0.8);

    // 实战面板三行：暴击 / 暴伤 / 效率
    let rows = [
        ("暴击", format!("{:.1}%", card.crit_rate_pct), C_GOLD),
        ("暴伤", format!("{:.1}%", card.crit_dmg_pct), C_GOLD),
        (
            "效率",
            format!("{:.1}%", card.er_pct),
            if card.er_pct + 0.05 >= card.target_er_pct {
                C_SUCCESS
            } else {
                C_WARNING
            },
        ),
    ];
    for (index, (label, value, color)) in rows.iter().enumerate() {
        let row_y = HERO_Y + 132.0 + index as f32 * 28.0;
        font.draw_right(canvas, right_x - 140.0, row_y, 14.0, C_MUTED, label, false);
        font.draw_right(canvas, right_x, row_y, 16.0, *color, value, true);
    }

    // 右下角：主推套装小字
    let sonata_hint = card
        .slots
        .first()
        .map(|slot| format!("套装 · {}", slot.sonata_set))
        .unwrap_or_else(|| "套装 · 暂无数据".to_string());
    font.draw_right(
        canvas,
        right_x,
        HERO_Y + 214.0,
        11.0,
        C_MUTED,
        &sonata_hint,
        false,
    );
}

// ============================================================
// 声骸卡片区：5 槽位并排
// ============================================================

const ECHO_ROW_Y: f32 = 276.0;
const ECHO_CARD_H: f32 = 440.0;
const ECHO_CARD_W: f32 = 235.0;
const ECHO_CARD_GAP: f32 = 14.0;
const ECHO_CARD_PAD: f32 = 14.0;

fn draw_echo_cards(
    canvas: &mut Canvas,
    font: &FontKit,
    db: &GameDatabase,
    assets: &AssetIndex,
    card: &RosterCharacterCard,
) {
    for index in 0..5usize {
        let x = HERO_X + index as f32 * (ECHO_CARD_W + ECHO_CARD_GAP);
        match card.slots.get(index) {
            Some(slot) => draw_echo_card(canvas, font, db, assets, x, ECHO_ROW_Y, slot, index),
            None => draw_empty_slot(canvas, font, x, ECHO_ROW_Y, index),
        }
    }
}

fn draw_echo_card(
    canvas: &mut Canvas,
    font: &FontKit,
    db: &GameDatabase,
    assets: &AssetIndex,
    x: f32,
    y: f32,
    slot: &crate::ui::state::EchoSlotPreview,
    index: usize,
) {
    // 卡底 + 描边
    canvas.fill_round(x, y, ECHO_CARD_W, ECHO_CARD_H, 12.0, C_CARD);
    canvas.stroke_round(x, y, ECHO_CARD_W, ECHO_CARD_H, 12.0, 1.0, C_BORDER);

    // 声骸头像（合成到圆角框；缺失时占位）
    let icon_box = (x + ECHO_CARD_PAD, y + ECHO_CARD_PAD, 52.0, 52.0);
    match assets
        .echo_icon(db, &slot.echo_name)
        .and_then(|p| load_rgba(&p))
    {
        Some(icon) => {
            canvas.draw_image_cover(&icon, icon_box.0, icon_box.1, icon_box.2, icon_box.3, 8.0)
        }
        None => draw_placeholder(canvas, font, icon_box, &slot.echo_name),
    }
    canvas.stroke_round(
        icon_box.0, icon_box.1, icon_box.2, icon_box.3, 8.0, 1.0, C_BORDER,
    );

    // 槽位角标（右上，独立于名称行，避免覆盖）
    let slot_label = format!("{}-{}", index + 1, slot.slot_index);
    let badge_width = font.width(9.0, &slot_label) + 12.0;
    draw_chip(
        canvas,
        font,
        x + ECHO_CARD_W - ECHO_CARD_PAD - badge_width,
        y + 8.0,
        &slot_label,
        9.0,
        C_MUTED,
        0.10,
    );

    // COST chip + 单件得分 / 评级（在头像右侧）
    let text_x = icon_box.0 + icon_box.2 + 10.0;
    draw_chip(
        canvas,
        font,
        text_x,
        y + 14.0,
        &format!("{}C", slot.cost),
        10.0,
        C_CYAN,
        0.14,
    );

    let score_text = format!("{:.1}", slot.score);
    font.draw(canvas, text_x, y + 36.0, 22.0, C_GOLD, &score_text, true);
    let score_width = font.width(22.0, &score_text);
    let grade = slot.grade.clone();
    draw_chip(
        canvas,
        font,
        text_x + score_width + 6.0,
        y + 40.0,
        &grade,
        11.0,
        grade_color(&grade),
        0.16,
    );

    // 声骸名（独占一行，宽度拉满）
    let full_width = ECHO_CARD_W - ECHO_CARD_PAD * 2.0;
    let echo_name = font.truncate(13.0, &slot.echo_name, full_width);
    font.draw(
        canvas,
        x + ECHO_CARD_PAD,
        y + 74.0,
        13.0,
        C_TEXT,
        &echo_name,
        true,
    );

    // 分隔线
    canvas.hline(
        x + ECHO_CARD_PAD,
        x + ECHO_CARD_W - ECHO_CARD_PAD,
        y + 94.0,
        C_BORDER,
        0.7,
    );

    // 主词条
    let main_stat = font.truncate(12.0, &slot.main_stat_text, full_width);
    font.draw(
        canvas,
        x + ECHO_CARD_PAD,
        y + 102.0,
        12.0,
        C_CYAN,
        &main_stat,
        false,
    );

    // 套装 + 副词条数量
    let sub_count = slot.substats.len();
    let meta = font.truncate(
        10.0,
        &format!("{} · 副词条 {}/5", slot.sonata_set, sub_count),
        full_width,
    );
    font.draw(
        canvas,
        x + ECHO_CARD_PAD,
        y + 120.0,
        10.0,
        C_MUTED,
        &meta,
        false,
    );

    // 副词条档位列表（最多 5 条）
    if slot.substats.is_empty() {
        font.draw_center(
            canvas,
            x + ECHO_CARD_W * 0.5,
            y + 200.0,
            11.0,
            C_MUTED,
            "暂无副词条数据",
            false,
        );
        return;
    }

    let row_start = y + 146.0;
    let row_height = 52.0;
    let bars_width = ECHO_CARD_W - ECHO_CARD_PAD * 2.0;

    for (row_index, (label, value, tier, total, _score)) in slot.substats.iter().take(5).enumerate()
    {
        let row_y = row_start + row_index as f32 * row_height;
        let total = normalize_total(*total);
        let tier = (*tier).min(total);
        let color = tier_color(tier, total);

        let label_text = font.truncate(11.0, label, bars_width - 62.0);
        font.draw(
            canvas,
            x + ECHO_CARD_PAD,
            row_y,
            11.0,
            C_SECONDARY,
            &label_text,
            false,
        );
        font.draw_right(
            canvas,
            x + ECHO_CARD_W - ECHO_CARD_PAD,
            row_y,
            11.0,
            color,
            value,
            true,
        );

        // 8 格 / 4 格档位进度条
        let bar_y = row_y + 20.0;
        let bar_h = 6.0;
        let gap = 3.0;
        let cell_w = ((bars_width - gap * (total as f32 - 1.0)) / total as f32).max(1.0);
        for cell in 0..total {
            let cell_x = x + ECHO_CARD_PAD + cell as f32 * (cell_w + gap);
            let cell_color = if cell < tier { color } else { C_TRACK };
            canvas.fill_round(cell_x, bar_y, cell_w, bar_h, 2.0, cell_color);
        }
    }
}

fn draw_empty_slot(canvas: &mut Canvas, font: &FontKit, x: f32, y: f32, index: usize) {
    canvas.fill_round(x, y, ECHO_CARD_W, ECHO_CARD_H, 12.0, C_CARD.opacity(0.55));
    canvas.stroke_round(
        x,
        y,
        ECHO_CARD_W,
        ECHO_CARD_H,
        12.0,
        1.0,
        C_BORDER.opacity(0.5),
    );

    let label = format!("{} 号位", index + 1);
    font.draw_center(
        canvas,
        x + ECHO_CARD_W * 0.5,
        y + 170.0,
        13.0,
        C_MUTED,
        &label,
        false,
    );
    font.draw_center(
        canvas,
        x + ECHO_CARD_W * 0.5,
        y + 192.0,
        11.0,
        C_MUTED.opacity(0.8),
        "空槽位 · 待录入",
        false,
    );
}

fn draw_footer(canvas: &mut Canvas, font: &FontKit) {
    font.draw(
        canvas,
        HERO_X,
        CANVAS_H as f32 - 22.0,
        10.0,
        C_MUTED,
        "离线渲染 · 纯 Rust image + ab_glyph · 1280×760 · 数据仅存本地 SQLite",
        false,
    );
    font.draw_right(
        canvas,
        CANVAS_W as f32 - HERO_X,
        CANVAS_H as f32 - 22.0,
        10.0,
        C_MUTED,
        "Wuthering Waves Echo Helper",
        false,
    );
}

// ============================================================
// 小工具
// ============================================================

/// 让 `Rgba<u8>` 支持 `.opacity()` 写法（返回带 alpha 的同色）。
trait RgbaOpacity {
    fn opacity(self, alpha: f32) -> Rgba<u8>;
}

impl RgbaOpacity for Rgba<u8> {
    fn opacity(self, alpha: f32) -> Rgba<u8> {
        Rgba([
            self[0],
            self[1],
            self[2],
            (alpha.clamp(0.0, 1.0) * 255.0) as u8,
        ])
    }
}

fn normalize_total(total: usize) -> usize {
    if total == 4 {
        4
    } else {
        8
    }
}

fn tier_color(tier: usize, total: usize) -> Rgba<u8> {
    if total <= 4 {
        match tier {
            4 => C_TIER_GOLD,
            3 => C_TIER_PURPLE,
            2 => C_TIER_CYAN,
            _ => C_TIER_SLATE,
        }
    } else {
        match tier {
            7..=8 => C_TIER_GOLD,
            5..=6 => C_TIER_PURPLE,
            4 => C_TIER_CYAN,
            _ => C_TIER_SLATE,
        }
    }
}

fn grade_color(grade: &str) -> Rgba<u8> {
    if grade.starts_with("ACE") || grade.starts_with("SSS") {
        C_TIER_GOLD
    } else if grade.starts_with("SS") || grade.starts_with('S') {
        C_TIER_PURPLE
    } else if grade.starts_with('A') {
        C_TIER_CYAN
    } else if grade.starts_with('B') {
        C_WARNING
    } else {
        C_DANGER
    }
}

/// 绘制小 chip（圆角底 + 1px 描边 + 文本），返回占用宽度。
fn draw_chip(
    canvas: &mut Canvas,
    font: &FontKit,
    x: f32,
    y: f32,
    text: &str,
    size: f32,
    color: Rgba<u8>,
    background_alpha: f32,
) -> f32 {
    let width = (font.width(size, text) + 16.0).max(20.0);
    let height = size + 12.0;
    canvas.fill_round(x, y, width, height, 6.0, color.opacity(background_alpha));
    canvas.stroke_round(x, y, width, height, 6.0, 1.0, color.opacity(0.45));
    font.draw_center(
        canvas,
        x + width * 0.5,
        y + (height - size) * 0.5 - 1.0,
        size,
        color,
        text,
        false,
    );
    width
}

fn load_rgba(path: &Path) -> Option<RgbaImage> {
    image::open(path).ok().map(|image| image.to_rgba8())
}

/// 图片缺失时的占位块：暗底 + 首字 + 细描边。
fn draw_placeholder(canvas: &mut Canvas, font: &FontKit, rect: (f32, f32, f32, f32), label: &str) {
    let (x, y, width, height) = rect;
    canvas.fill_round(x, y, width, height, 10.0, C_TRACK);
    canvas.stroke_round(x, y, width, height, 10.0, 1.0, C_BORDER);
    let initial: String = label
        .chars()
        .next()
        .map(|c| c.to_string())
        .unwrap_or_default();
    let size = (height * 0.4).min(56.0);
    font.draw_center(
        canvas,
        x + width * 0.5,
        y + height * 0.5 - size * 0.45,
        size,
        C_MUTED,
        &initial,
        true,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::state::EchoSlotPreview;

    /// 与 `AppState::load_default()` 中「绯雪」演示卡一致的练度卡（此处显式构造，避免测试依赖 UI 状态）。
    fn feixue_demo_card() -> RosterCharacterCard {
        let slot = |slot_index: u8,
                    echo_name: &str,
                    cost: u8,
                    main_stat_text: &str,
                    score: f64,
                    grade: &str,
                    substats: Vec<(&str, &str, usize, usize)>| EchoSlotPreview {
            slot_index,
            echo_name: echo_name.to_string(),
            cost,
            sonata_set: "雪落无声之愿".to_string(),
            main_stat_text: main_stat_text.to_string(),
            score,
            grade: grade.to_string(),
            substats: substats
                .into_iter()
                .map(|(label, value, tier, total)| {
                    (label.to_string(), value.to_string(), tier, total, 0.0)
                })
                .collect(),
        };

        RosterCharacterCard {
            character_id: "feixue".to_string(),
            name: "绯雪".to_string(),
            element: "冷凝".to_string(),
            sequence: 6,
            weapon_name: "灼霜".to_string(),
            weapon_level: 90,
            weapon_rank: 1,
            total_score: 368.4,
            avg_grade: "S+".to_string(),
            effective_rolls: 21,
            crit_rate_pct: 81.4,
            crit_dmg_pct: 224.8,
            er_pct: 131.6,
            target_er_pct: 125.0,
            combat_panel: None,
            self_buff_tags: Vec::new(),
            slots: vec![
                slot(
                    1,
                    "共鸣回响·鸣式·虚造神型",
                    4,
                    "暴击率 22.0%",
                    76.4,
                    "SS",
                    vec![
                        ("暴击率", "6.9%", 2, 8),
                        ("攻击%", "8.6%", 4, 8),
                        ("共鸣效率", "10.0%", 5, 8),
                        ("普攻伤害加成", "7.1%", 2, 8),
                        ("小攻击", "50", 3, 4),
                    ],
                ),
                slot(
                    2,
                    "风鳞蜃甲",
                    3,
                    "冷凝伤害加成 30.0%",
                    70.9,
                    "S",
                    vec![
                        ("暴击率", "8.1%", 4, 8),
                        ("普攻伤害加成", "11.6%", 8, 8),
                        ("共鸣效率", "10.0%", 5, 8),
                        ("攻击%", "10.9%", 7, 8),
                        ("暴击伤害", "15.0%", 3, 8),
                    ],
                ),
                slot(
                    3,
                    "异相·格洛玛图",
                    3,
                    "冷凝伤害加成 30.0%",
                    70.1,
                    "S",
                    vec![
                        ("攻击%", "10.9%", 7, 8),
                        ("暴击率", "8.7%", 5, 8),
                        ("共鸣解放伤害加成", "8.6%", 4, 8),
                        ("共鸣效率", "11.6%", 7, 8),
                    ],
                ),
                slot(
                    4,
                    "冰盈舞者",
                    1,
                    "攻击% 18.0%",
                    63.7,
                    "A",
                    vec![
                        ("暴击伤害", "19.8%", 7, 8),
                        ("暴击率", "9.9%", 7, 8),
                        ("共鸣解放伤害加成", "7.9%", 3, 8),
                    ],
                ),
                slot(
                    5,
                    "雪舞精灵",
                    1,
                    "攻击% 18.0%",
                    87.3,
                    "SSS",
                    vec![
                        ("暴击率", "9.3%", 6, 8),
                        ("暴击伤害", "18.6%", 6, 8),
                        ("攻击%", "10.1%", 6, 8),
                        ("小防御", "50", 2, 4),
                    ],
                ),
            ],
        }
    }

    #[test]
    fn exports_feixue_card_png() {
        let project_root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let db = GameDatabase::load_from_dir(&project_root.join("data"))
            .expect("load data/ game database");
        let assets = AssetIndex::load(project_root);
        let card = feixue_demo_card();
        let out = std::env::temp_dir().join("wuwa_test_card.png");

        let written =
            export_character_card_png(&db, &assets, &card, &out).expect("export card png");
        assert!(
            written.exists(),
            "exported card png missing: {}",
            written.display()
        );

        let image = image::open(&written)
            .expect("re-open exported png")
            .to_rgba8();
        assert_eq!(image.dimensions(), (CANVAS_W, CANVAS_H));
    }
}

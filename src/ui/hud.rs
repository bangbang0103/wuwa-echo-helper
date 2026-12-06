//! Game HUD Overlay — borderless translucent card, always-visible Top-5 A+ 适配角色, no static-weight clutter.

use std::path::PathBuf;

use gpui::{
    canvas, div, img, point, prelude::*, px, AnyElement, Context, Entity, FontWeight, IntoElement,
    ObjectFit, PathBuilder, Render, Window,
};

use crate::ui::state::AppState;
use crate::ui::theme;

pub struct HudView {
    pub state: Entity<AppState>,
}

impl HudView {
    pub fn new(state: Entity<AppState>) -> Self {
        Self { state }
    }
}

struct SubRow {
    label: String,
    value: String,
    tier: usize,
    total: usize,
    weight: f64,
    contrib: String,
}

/// Shared element icon renderer (falls back to compact text if icon missing).
pub fn render_element_icon(path: Option<PathBuf>, fallback: &str, size: f32) -> AnyElement {
    match path {
        Some(p) => img(p)
            .w(px(size))
            .h(px(size))
            .object_fit(ObjectFit::Contain)
            .flex_shrink_0()
            .into_any_element(),
        None => div()
            .text_size(px(10.0))
            .text_color(theme::color_for_element(fallback))
            .flex_shrink_0()
            .child(fallback.to_string())
            .into_any_element(),
    }
}

/// Shared substat tier pip bar — lit count = tier, color = substat WEIGHT (higher weight = richer color).
pub fn render_tier_pips(tier: usize, total: usize, weight: f64) -> AnyElement {
    let slots = if total <= 4 { 4 } else { 8 };
    let lit = tier.min(slots);
    let color = theme::color_for_weight(weight);
    let mut bar = div()
        .flex_1()
        .min_w(px(64.0))
        .flex()
        .items_center()
        .gap(px(2.5));
    for i in 0..slots {
        bar = bar.child(
            div()
                .flex_1()
                .h(px(4.0))
                .rounded(px(1.5))
                .bg(if i < lit { color } else { theme::tier_empty() }),
        );
    }
    bar.into_any_element()
}

/// 6-segment circular Resonance Chain ring colored by character element,
/// with an appropriately sized Roman numeral (`0`, `I`..`VI`) centered inside.
pub fn render_chain_nodes(sequence: u8, element: &str, size: f32) -> AnyElement {
    let lit = (sequence as usize).min(6);
    let active_color = theme::color_for_element(element);
    let inactive_color = theme::surface_highest();

    let roman = match lit {
        0 => "0",
        1 => "I",
        2 => "II",
        3 => "III",
        4 => "IV",
        5 => "V",
        _ => "VI",
    };

    // Scale Roman numeral font size based on character width so `III` fits cleanly inside the ring
    let font_size = match lit {
        3 => size * 0.25,
        2 | 4 | 6 => size * 0.30,
        _ => size * 0.35,
    };

    let ring_canvas = canvas(
        |_bounds, _window, _cx| (),
        move |bounds, _state, window, _cx| {
            let cx_pt = bounds.origin.x + bounds.size.width / 2.0;
            let cy_pt = bounds.origin.y + bounds.size.height / 2.0;
            let dim = bounds.size.width.min(bounds.size.height);
            let r_out = dim * 0.48;
            let r_in = dim * 0.40;

            let seg_step = std::f32::consts::TAU / 6.0;
            let half_gap = 8.0_f32.to_radians();
            let arc_steps: usize = 10;

            for i in 0..6 {
                let start_a = -std::f32::consts::FRAC_PI_2 + (i as f32) * seg_step + half_gap;
                let end_a = -std::f32::consts::FRAC_PI_2 + ((i + 1) as f32) * seg_step - half_gap;

                let mut builder = PathBuilder::fill();
                for step in 0..=arc_steps {
                    let t = step as f32 / arc_steps as f32;
                    let a = start_a + (end_a - start_a) * t;
                    let pt = point(cx_pt + r_out * a.cos(), cy_pt + r_out * a.sin());
                    if step == 0 {
                        builder.move_to(pt);
                    } else {
                        builder.line_to(pt);
                    }
                }
                for step in (0..=arc_steps).rev() {
                    let t = step as f32 / arc_steps as f32;
                    let a = start_a + (end_a - start_a) * t;
                    let pt = point(cx_pt + r_in * a.cos(), cy_pt + r_in * a.sin());
                    builder.line_to(pt);
                }
                builder.close();

                if let Ok(path) = builder.build() {
                    let col = if i < lit { active_color } else { inactive_color };
                    window.paint_path(path, col);
                }
            }
        },
    )
    .size(px(size));

    div()
        .relative()
        .size(px(size))
        .flex_shrink_0()
        .child(ring_canvas)
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(font_size))
                .line_height(px(font_size))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if lit > 0 {
                    active_color
                } else {
                    theme::text_muted()
                })
                .child(roman),
        )
        .into_any_element()
}

impl Render for HudView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = self.state.read(cx);
        let det = &s.current_detection;
        let score = s.current_score.as_ref();

        let echo_name = det
            .echo_name
            .clone()
            .unwrap_or_else(|| "未识别声骸".into());
        let echo_icon: Option<PathBuf> = s.assets.echo_icon(&s.db, &echo_name);
        let cost_lv = format!(
            "{}C · +{}",
            det.cost.map(|c| c.to_string()).unwrap_or_else(|| "?".into()),
            det.level.map(|l| l.to_string()).unwrap_or_else(|| "?".into()),
        );
        let char_name = score
            .map(|sc| sc.character_name.clone())
            .or_else(|| det.character_name.clone())
            .unwrap_or_else(|| "未绑定角色".into());
        let char_element = s
            .db
            .find_character(&char_name)
            .map(|c| c.element.clone())
            .unwrap_or_default();
        let char_elem_icon = s.assets.element_icon(&char_element);
        let sequence = score.map(|sc| sc.sequence).unwrap_or(0);

        let main_stat_text = det
            .main_stat
            .as_ref()
            .map(|m| {
                if m.is_percent {
                    format!("{} {:.1}%", m.label, m.value)
                } else {
                    format!("{} {}", m.label, m.value.round() as i64)
                }
            })
            .unwrap_or_else(|| "主词条未知".into());

        let (score_text, grade, main_valid, advice) = match score {
            Some(sc) => (
                format!("{:.1}", sc.final_score),
                sc.grade.clone(),
                sc.main_stat_valid,
                sc.unmaxed_advice
                    .as_ref()
                    .map(|a| format!("{} · {}", a.verdict, a.reason)),
            ),
            None => ("—".into(), "".into(), true, None),
        };

        let sub_rows: Vec<SubRow> = if let Some(sc) = score {
            sc.substat_details
                .iter()
                .map(|sub| SubRow {
                    label: sub.label.clone(),
                    value: if sub.is_percent {
                        format!("{:.1}%", sub.snapped_value)
                    } else {
                        format!("{}", sub.snapped_value.round() as i64)
                    },
                    tier: sub.tier_index,
                    total: sub.total_tiers,
                    weight: sub.weight,
                    contrib: format!("+{:.1}", sub.contribution_pct),
                })
                .collect()
        } else {
            det.substats
                .iter()
                .map(|sub| SubRow {
                    label: sub.label.clone(),
                    value: if sub.is_percent {
                        format!("{:.1}%", sub.snapped_value)
                    } else {
                        format!("{}", sub.snapped_value.round() as i64)
                    },
                    tier: sub.tier_index,
                    total: sub.total_tiers,
                    weight: crate::ui::state::infer_substat_weight(&sub.label),
                    contrib: "—".into(),
                })
                .collect()
        };

        let interactive = s.hud_interactive;

        // Top-5 A+ compatible characters (sonata + main stat + score >= A)
        let matches: Vec<(String, String, String, Option<PathBuf>)> = s
            .cross_matches
            .iter()
            .take(5)
            .map(|m| {
                (
                    m.character_name.clone(),
                    format!("{:.1}", m.score),
                    m.grade.clone(),
                    s.assets.character_circle(&s.db, &m.character_id),
                )
            })
            .collect();

        // Borderless translucent HUD container (no outer border!)
        let mut root = div()
            .flex()
            .flex_col()
            .size_full()
            .bg(theme::hud_glass())
            .rounded(px(10.0))
            .p(px(16.0))
            .gap(px(13.0))
            .text_color(theme::text_primary());

        // 1. Header: Circular Echo Icon + Name/Meta/Chain + Score/Grade
        let icon_el: AnyElement = match echo_icon {
            Some(p) => img(p)
                .w(px(40.0))
                .h(px(40.0))
                .rounded(px(20.0))
                .object_fit(ObjectFit::Cover)
                .flex_shrink_0()
                .into_any_element(),
            None => div()
                .size(px(40.0))
                .rounded(px(20.0))
                .bg(theme::surface())
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.0))
                .text_color(theme::text_muted())
                .child("声")
                .into_any_element(),
        };

        root = root.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .min_w_0()
                        .child(icon_el)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(3.0))
                                .min_w_0()
                                .child(
                                    div()
                                        .text_size(px(14.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme::text_primary())
                                        .truncate()
                                        .child(echo_name),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(5.0))
                                        .text_size(px(11.0))
                                        .text_color(theme::text_muted())
                                        .child(format!("{} ·", cost_lv))
                                        .child(render_element_icon(char_elem_icon, &char_element, 14.0))
                                        .child(char_name)
                                        .child(render_chain_nodes(sequence, &char_element, 22.0)),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap(px(5.0))
                        .flex_shrink_0()
                        .child(
                            div()
                                .text_size(px(28.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(if score.is_some() {
                                    theme::color_for_grade(&grade)
                                } else {
                                    theme::text_muted()
                                })
                                .child(score_text),
                        )
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::text_secondary())
                                .child(grade),
                        ),
                ),
        );

        // 2. Main Stat & Unmaxed Advice Line
        let mut meta_bar = div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .pb(px(10.0))
            .border_b_1()
            .border_color(theme::border_subtle())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(12.0))
                    .child(
                        div()
                            .text_color(theme::text_secondary())
                            .child(main_stat_text),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(if main_valid {
                                theme::success()
                            } else {
                                theme::danger()
                            })
                            .child(if main_valid { "主词条契合" } else { "主词条偏离" }),
                    ),
            );
        if let Some(adv) = advice {
            meta_bar = meta_bar.child(
                div()
                    .text_size(px(11.0))
                    .text_color(theme::warning())
                    .truncate()
                    .child(adv),
            );
        }
        root = root.child(meta_bar);

        // 3. Substat Tier Rows
        let mut subs_col = div().w_full().flex().flex_col().gap(px(8.0));
        if sub_rows.is_empty() {
            subs_col = subs_col.child(
                div()
                    .py(px(14.0))
                    .text_size(px(12.0))
                    .text_color(theme::text_muted())
                    .child("暂无已解锁副词条"),
            );
        } else {
            for r in sub_rows {
                subs_col = subs_col.child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .w(px(88.0))
                                .text_size(px(12.0))
                                .text_color(theme::text_secondary())
                                .truncate()
                                .child(r.label),
                        )
                        .child(
                            div()
                                .w(px(46.0))
                                .text_size(px(12.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme::text_primary())
                                .child(r.value),
                        )
                        .child(render_tier_pips(r.tier, r.total, r.weight))
                        .child(
                            div()
                                .w(px(36.0))
                                .text_size(px(11.0))
                                .text_color(theme::text_muted())
                                .child(r.contrib),
                        ),
                );
            }
        }
        root = root.child(subs_col);

        // 4. Always-Expanded "适配角色" (Top-5, Sonata + Main Stat + Grade >= A)
        let mut fit_section = div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .pt(px(10.0))
            .border_t_1()
            .border_color(theme::border_subtle())
            .child(
                div()
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme::text_muted())
                    .child("适配角色"),
            );

        if matches.is_empty() {
            fit_section = fit_section.child(
                div()
                    .text_size(px(11.0))
                    .text_color(theme::text_muted())
                    .child("暂无 A 级以上适配角色"),
            );
        } else {
            for (name, sc, gr, avatar) in matches {
                let av: AnyElement = match avatar {
                    Some(p) => img(p)
                        .w(px(20.0))
                        .h(px(20.0))
                        .rounded(px(10.0))
                        .object_fit(ObjectFit::Cover)
                        .into_any_element(),
                    None => div()
                        .size(px(20.0))
                        .rounded(px(10.0))
                        .bg(theme::surface())
                        .into_any_element(),
                };
                fit_section = fit_section.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .py(px(1.5))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(av)
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(theme::text_secondary())
                                        .child(name),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme::accent_gold())
                                        .child(sc),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(theme::color_for_grade(&gr))
                                        .child(gr),
                                ),
                        ),
                );
            }
        }
        root = root.child(fit_section);

        // 5. Quiet Bottom Controls
        root = root.child(
            div()
                .mt_auto()
                .pt(px(8.0))
                .border_t_1()
                .border_color(theme::border_subtle())
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .id("hud-toggle-lock")
                        .cursor_pointer()
                        .text_size(px(11.0))
                        .text_color(if interactive {
                            theme::accent_gold()
                        } else {
                            theme::text_muted()
                        })
                        .child(if interactive {
                            "交互中 · 点此穿透"
                        } else {
                            "穿透中 · 按 Alt 解锁"
                        })
                        .on_click(cx.listener(|this, _ev, _window, cx| {
                            this.state.update(cx, |s, cx| {
                                s.hud_interactive = !s.hud_interactive;
                                cx.notify();
                            });
                        })),
                )
                .child(
                    div()
                        .id("hud-next-sample")
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(4.0))
                        .cursor_pointer()
                        .bg(theme::surface())
                        .hover(|s| s.bg(theme::surface_high()))
                        .text_size(px(11.0))
                        .text_color(theme::text_secondary())
                        .child("下一张截图")
                        .on_click(cx.listener(|this, _ev, _window, cx| {
                            this.state.update(cx, |s, cx| {
                                s.run_next_sample_ocr();
                                cx.notify();
                            });
                        })),
                ),
        );

        root
    }
}

//! Dashboard Echo Backpack — grid of all recorded echoes with top-left equipped character avatar
//! and right-side click-to-inspect detail panel.

use std::path::PathBuf;

use gpui::{
    div, img, prelude::*, px, AnyElement, Context, Entity, FontWeight, IntoElement, ObjectFit,
    Render, Window,
};

use crate::ui::hud::render_tier_pips;
use crate::ui::state::AppState;
use crate::ui::theme;

pub struct BackpackView {
    pub state: Entity<AppState>,
}

impl BackpackView {
    pub fn new(state: Entity<AppState>) -> Self {
        Self { state }
    }
}

fn circle_icon(path: Option<PathBuf>, fallback: &str, size: f32) -> AnyElement {
    match path {
        Some(p) => img(p)
            .w(px(size))
            .h(px(size))
            .rounded(px(size / 2.0))
            .object_fit(ObjectFit::Cover)
            .flex_shrink_0()
            .into_any_element(),
        None => div()
            .size(px(size))
            .rounded(px(size / 2.0))
            .bg(theme::surface())
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(size * 0.36))
            .text_color(theme::text_muted())
            .flex_shrink_0()
            .child(fallback.to_string())
            .into_any_element(),
    }
}

impl Render for BackpackView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = self.state.read(cx);
        let selected_idx = s
            .selected_backpack_idx
            .min(s.backpack_echoes.len().saturating_sub(1));

        struct CardSnap {
            idx: usize,
            echo_name: String,
            cost: u8,
            level: u8,
            sonata_set: String,
            main_stat_text: String,
            score: f64,
            grade: String,
            echo_icon: Option<PathBuf>,
            equipped_name: Option<String>,
            equipped_avatar: Option<PathBuf>,
            substats: Vec<(String, String, usize, usize, f64, f64)>,
        }

        let cards: Vec<CardSnap> = s
            .backpack_echoes
            .iter()
            .enumerate()
            .map(|(idx, item)| {
                let echo_icon = s.assets.echo_icon(&s.db, &item.echo_name);
                let (equipped_name, equipped_avatar) = match &item.equipped_by {
                    Some(cid) => {
                        let cname = s
                            .db
                            .find_character(cid)
                            .map(|c| c.name.clone())
                            .unwrap_or_else(|| cid.clone());
                        let av = s.assets.character_circle(&s.db, cid);
                        (Some(cname), av)
                    }
                    None => (None, None),
                };
                CardSnap {
                    idx,
                    echo_name: item.echo_name.clone(),
                    cost: item.cost,
                    level: item.level,
                    sonata_set: item.sonata_set.clone(),
                    main_stat_text: item.main_stat_text.clone(),
                    score: item.score,
                    grade: item.grade.clone(),
                    echo_icon,
                    equipped_name,
                    equipped_avatar,
                    substats: item.substats.clone(),
                }
            })
            .collect();

        let total_count = cards.len();
        let equipped_count = cards.iter().filter(|c| c.equipped_name.is_some()).count();

        // Left: Grid of Echo Cards
        let mut grid = div().flex().flex_wrap().gap(px(12.0));
        for c in &cards {
            let idx = c.idx;
            let active = idx == selected_idx;
            let mut card = div()
                .id(("bp-echo-card", idx))
                .relative()
                .w(px(164.0))
                .p(px(12.0))
                .rounded(px(8.0))
                .cursor_pointer()
                .bg(if active {
                    theme::surface()
                } else {
                    theme::surface_low()
                })
                .hover(|st| st.bg(theme::surface()))
                .border_1()
                .border_color(if active {
                    theme::border_active()
                } else {
                    theme::border_subtle()
                })
                .flex()
                .flex_col()
                .gap(px(8.0))
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    this.state.update(cx, |st, cx| {
                        st.selected_backpack_idx = idx;
                        cx.notify();
                    });
                }));

            // Top-left equipped character avatar badge
            if let Some(cname) = &c.equipped_name {
                let init = cname.chars().next().unwrap_or('角').to_string();
                card = card.child(
                    div()
                        .absolute()
                        .top(px(8.0))
                        .left(px(8.0))
                        .rounded(px(14.0))
                        .border_2()
                        .border_color(if active {
                            theme::surface()
                        } else {
                            theme::surface_low()
                        })
                        .child(circle_icon(c.equipped_avatar.clone(), &init, 24.0)),
                );
            }

            // Top-right Cost + Level tag
            card = card.child(
                div()
                    .w_full()
                    .flex()
                    .justify_end()
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(theme::text_muted())
                            .child(format!("{}C +{}", c.cost, c.level)),
                    ),
            );

            // Center circular echo icon
            card = card.child(
                div()
                    .w_full()
                    .flex()
                    .justify_center()
                    .py(px(2.0))
                    .child(circle_icon(c.echo_icon.clone(), "声", 50.0)),
            );

            // Echo name + Main stat
            card = card.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme::text_primary())
                            .truncate()
                            .child(c.echo_name.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(theme::text_muted())
                            .truncate()
                            .child(c.main_stat_text.clone()),
                    ),
            );

            // Footer: Score + Grade
            card = card.child(
                div()
                    .pt(px(6.0))
                    .border_t_1()
                    .border_color(theme::border_subtle())
                    .flex()
                    .items_baseline()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::color_for_grade(&c.grade))
                            .child(format!("{:.1}", c.score)),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme::color_for_grade(&c.grade))
                            .child(c.grade.clone()),
                    ),
            );

            grid = grid.child(card);
        }

        // Right: Selected Echo Detail Panel
        let detail_panel: AnyElement = if let Some(sel) = cards.get(selected_idx) {
            let mut sub_rows = div().w_full().flex().flex_col().gap(px(8.0));
            for (label, val, tier, total, sub_score, weight) in &sel.substats {
                sub_rows = sub_rows.child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .w(px(78.0))
                                .flex_shrink_0()
                                .text_size(px(11.5))
                                .text_color(theme::text_secondary())
                                .truncate()
                                .child(label.clone()),
                        )
                        .child(
                            div()
                                .w(px(46.0))
                                .flex_shrink_0()
                                .text_size(px(11.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme::text_primary())
                                .child(val.clone()),
                        )
                        .child(render_tier_pips(*tier, *total, *weight))
                        .child(
                            div()
                                .w(px(36.0))
                                .flex_shrink_0()
                                .flex()
                                .justify_end()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if *sub_score > 0.05 {
                                    theme::accent_gold()
                                } else {
                                    theme::text_muted()
                                })
                                .child(if *sub_score > 0.05 {
                                    format!("+{:.1}", sub_score)
                                } else {
                                    "—".into()
                                }),
                        ),
                );
            }

            let equip_row: AnyElement = match &sel.equipped_name {
                Some(cname) => {
                    let init = cname.chars().next().unwrap_or('角').to_string();
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .px(px(8.0))
                        .py(px(4.0))
                        .rounded(px(6.0))
                        .bg(theme::surface())
                        .child(circle_icon(sel.equipped_avatar.clone(), &init, 20.0))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(theme::text_secondary())
                                .child(format!("已装备 · {}", cname)),
                        )
                        .into_any_element()
                }
                None => div()
                    .px(px(8.0))
                    .py(px(4.0))
                    .rounded(px(6.0))
                    .bg(theme::surface())
                    .text_size(px(11.0))
                    .text_color(theme::text_muted())
                    .child("未装备")
                    .into_any_element(),
            };

            div()
                .w(px(340.0))
                .flex_shrink_0()
                .p(px(18.0))
                .rounded(px(10.0))
                .bg(theme::surface_low())
                .border_1()
                .border_color(theme::border_subtle())
                .flex()
                .flex_col()
                .gap(px(14.0))
                // Header: Echo Icon + Name + Cost/Lv/Set
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .child(circle_icon(sel.echo_icon.clone(), "声", 52.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(3.0))
                                .min_w_0()
                                .child(
                                    div()
                                        .text_size(px(15.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme::text_primary())
                                        .truncate()
                                        .child(sel.echo_name.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(theme::text_muted())
                                        .child(format!(
                                            "{}C · +{} · {}",
                                            sel.cost, sel.level, sel.sonata_set
                                        )),
                                ),
                        ),
                )
                // Equipped Character Row
                .child(div().flex().items_center().child(equip_row))
                // Score + Main Stat Strip
                .child(
                    div()
                        .py(px(10.0))
                        .border_t_1()
                        .border_b_1()
                        .border_color(theme::border_subtle())
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(theme::text_muted())
                                        .child("主词条"),
                                )
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme::text_primary())
                                        .child(sel.main_stat_text.clone()),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_baseline()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .text_size(px(22.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(theme::color_for_grade(&sel.grade))
                                        .child(format!("{:.1}", sel.score)),
                                )
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(theme::color_for_grade(&sel.grade))
                                        .child(sel.grade.clone()),
                                ),
                        ),
                )
                // Substats
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme::text_muted())
                                .child("副词条详情"),
                        )
                        .child(sub_rows),
                )
                .into_any_element()
        } else {
            div()
                .w(px(340.0))
                .flex_shrink_0()
                .p(px(18.0))
                .rounded(px(10.0))
                .bg(theme::surface_low())
                .border_1()
                .border_color(theme::border_subtle())
                .text_size(px(12.0))
                .text_color(theme::text_muted())
                .child("点击左侧声骸查看详情")
                .into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .size_full()
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(16.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::text_primary())
                            .child("声骸背包"),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(theme::text_muted())
                            .child(format!("共 {} 枚 · 已装备 {}", total_count, equipped_count)),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .gap(px(16.0))
                    .child(
                        div()
                            .id("backpack-grid-scroll")
                            .flex_1()
                            .h_full()
                            .overflow_y_scroll()
                            .pr(px(4.0))
                            .child(grid),
                    )
                    .child(detail_panel),
            )
    }
}

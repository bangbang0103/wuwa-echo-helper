//! Dashboard Roster view:
//! - Full computed character stats (including self / weapon / sonata buffs & conversions)
//! - Visual 6-node Resonance Chain indicator
//! - Vertically stacked Echo cards, each split Left (circular icon + basic info) | Right (all substats + HUD pips + scores)

use std::path::PathBuf;

use gpui::{
    div, img, prelude::*, px, AnyElement, Context, Entity, FontWeight, IntoElement, ObjectFit,
    Render, Window,
};

use crate::ui::hud::{render_chain_nodes, render_element_icon, render_tier_pips};
use crate::ui::state::{infer_substat_weight, AppState, EchoSlotPreview};
use crate::ui::theme;

pub struct RosterView {
    pub state: Entity<AppState>,
}

impl RosterView {
    pub fn new(state: Entity<AppState>) -> Self {
        Self { state }
    }
}

fn render_avatar(path: Option<PathBuf>, fallback: &str, size: f32, radius: f32) -> AnyElement {
    match path {
        Some(p) => img(p)
            .w(px(size))
            .h(px(size))
            .rounded(px(radius))
            .object_fit(ObjectFit::Cover)
            .flex_shrink_0()
            .into_any_element(),
        None => div()
            .size(px(size))
            .rounded(px(radius))
            .bg(theme::surface())
            .border_1()
            .border_color(theme::border_subtle())
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(size * 0.36))
            .text_color(theme::text_muted())
            .child(fallback.to_string())
            .into_any_element(),
    }
}

/// Echo card: Left = circular avatar + basic info + score | Right = all substats with HUD tier pips + scores.
fn render_horizontal_echo_card(slot: &EchoSlotPreview, icon: Option<PathBuf>) -> AnyElement {
    let mut sub_rows = div()
        .flex_1()
        .min_w(px(260.0))
        .flex()
        .flex_col()
        .gap(px(7.0));
    for (lbl, val, tier, total, sub_score) in &slot.substats {
        let w = infer_substat_weight(lbl);
        sub_rows = sub_rows.child(
            div()
                .w_full()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .w(px(96.0))
                        .flex_shrink_0()
                        .text_size(px(12.0))
                        .text_color(theme::text_secondary())
                        .truncate()
                        .child(lbl.clone()),
                )
                .child(
                    div()
                        .w(px(48.0))
                        .flex_shrink_0()
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme::text_primary())
                        .child(val.clone()),
                )
                .child(render_tier_pips(*tier, *total, w))
                .child(
                    div()
                        .w(px(40.0))
                        .flex_shrink_0()
                        .flex()
                        .justify_end()
                        .text_size(px(11.0))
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

    // Left panel: Circular echo avatar + name + cost/sonata + main stat + score
    let left_info = div()
        .w(px(236.0))
        .flex_shrink_0()
        .pr(px(16.0))
        .border_r_1()
        .border_color(theme::border_subtle())
        .flex()
        .flex_col()
        .justify_between()
        .gap(px(10.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(render_avatar(icon, "声", 44.0, 22.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::text_primary())
                                .truncate()
                                .child(slot.echo_name.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(theme::text_muted())
                                .truncate()
                                .child(format!("{}C · {}", slot.cost, slot.sonata_set)),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .items_baseline()
                .justify_between()
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(theme::text_secondary())
                        .truncate()
                        .child(slot.main_stat_text.clone()),
                )
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap(px(4.0))
                        .flex_shrink_0()
                        .child(
                            div()
                                .text_size(px(17.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme::color_for_grade(&slot.grade))
                                .child(format!("{:.1}", slot.score)),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(theme::text_secondary())
                                .child(slot.grade.clone()),
                        ),
                ),
        );

    div()
        .w_full()
        .flex_shrink_0()
        .p(px(14.0))
        .rounded(px(8.0))
        .bg(theme::surface_low())
        .border_1()
        .border_color(theme::border_subtle())
        .flex()
        .items_center()
        .gap(px(16.0))
        .child(left_info)
        .child(sub_rows)
        .into_any_element()
}

impl Render for RosterView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = self.state.read(cx);
        let selected_idx = s.selected_roster_idx.min(s.roster.len().saturating_sub(1));
        let stats_expanded = s.roster_stats_expanded;

        let list_items: Vec<(usize, String, String, Option<PathBuf>, u8, f64, Option<PathBuf>)> = s
            .roster
            .iter()
            .enumerate()
            .map(|(i, c)| {
                (
                    i,
                    c.name.clone(),
                    c.element.clone(),
                    s.assets.element_icon(&c.element),
                    c.sequence,
                    c.total_score,
                    s.assets.character_circle(&s.db, &c.character_id),
                )
            })
            .collect();

        let selected = s.roster.get(selected_idx).cloned();
        let selected_portrait = selected
            .as_ref()
            .and_then(|c| s.assets.character_portrait(&s.db, &c.character_id));
        let selected_elem_icon = selected
            .as_ref()
            .and_then(|c| s.assets.element_icon(&c.element));
        let selected_weapon_icon = selected
            .as_ref()
            .and_then(|c| s.assets.weapon_icon(&s.db, &c.weapon_name));

        let slot_icons: Vec<Option<PathBuf>> = selected
            .as_ref()
            .map(|c| {
                c.slots
                    .iter()
                    .map(|sl| s.assets.echo_icon(&s.db, &sl.echo_name))
                    .collect()
            })
            .unwrap_or_default();

        // Left Slim Character Selector
        let mut left_col = div()
            .w(px(212.0))
            .h_full()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .pr(px(18.0))
            .border_r_1()
            .border_color(theme::border_subtle())
            .child(
                div()
                    .pb(px(10.0))
                    .text_size(px(12.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme::text_muted())
                    .child(format!("已建档角色 ({})", list_items.len())),
            );

        for (i, name, elem, elem_icon, seq, score, avatar) in list_items {
            let active = i == selected_idx;
            let initial = name.chars().next().unwrap_or('角').to_string();
            left_col = left_col.child(
                div()
                    .id(("roster-char", i))
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(10.0))
                    .py(px(9.0))
                    .rounded(px(8.0))
                    .cursor_pointer()
                    .bg(if active {
                        theme::surface()
                    } else {
                        theme::bg_base()
                    })
                    .hover(|st| st.bg(theme::surface_low()))
                    .border_1()
                    .border_color(if active {
                        theme::border_strong()
                    } else {
                        theme::bg_base()
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(render_avatar(avatar, &initial, 34.0, 17.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .child(render_element_icon(elem_icon, &elem, 15.0))
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(if active {
                                                theme::text_primary()
                                            } else {
                                                theme::text_secondary()
                                            })
                                            .child(name),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(render_chain_nodes(seq, &elem, 24.0))
                            .child(
                                div()
                                    .w(px(28.0))
                                    .flex()
                                    .justify_end()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if active {
                                        theme::accent_gold()
                                    } else {
                                        theme::text_muted()
                                    })
                                    .child(format!("{:.0}", score)),
                            ),
                    )
                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                        this.state.update(cx, |st, cx| {
                            st.selected_roster_idx = i;
                            cx.notify();
                        });
                    })),
            );
        }

        // Right Detail Canvas (single smooth scroll container so nothing clips or squishes)
        let mut right_col = div()
            .id("roster-detail-scroll")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .pl(px(22.0))
            .pr(px(6.0));

        if let Some(ch) = selected {
            let initial = ch.name.chars().next().unwrap_or('角').to_string();

            let title_row = div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(render_element_icon(
                    selected_elem_icon.clone(),
                    &ch.element,
                    18.0,
                ))
                .child(
                    div()
                        .text_size(px(18.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::text_primary())
                        .child(ch.name.clone()),
                )
                .child(render_chain_nodes(ch.sequence, &ch.element, 28.0));

            let mut weapon_row = div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .text_size(px(12.0))
                .text_color(theme::text_secondary());
            if let Some(wp) = selected_weapon_icon {
                weapon_row = weapon_row.child(
                    img(wp)
                        .w(px(18.0))
                        .h(px(18.0))
                        .rounded(px(3.0))
                        .object_fit(ObjectFit::Cover),
                );
            }
            weapon_row = weapon_row
                .child(format!("{} · {}阶", ch.weapon_name, ch.weapon_rank))
                .child(
                    div()
                        .text_color(theme::text_muted())
                        .child(format!("· 有效词条 {}", ch.effective_rolls)),
                );

            // Vertical Collapsible Character Attributes (Default: 6 core stats; Expandable: non-zero bonuses)
            let stat_row = |icon: Option<PathBuf>, k: String, v: String, col: gpui::Hsla| {
                let mut left = div().flex().items_center().gap(px(6.0));
                if let Some(ic) = icon {
                    left = left.child(
                        img(ic)
                            .w(px(14.0))
                            .h(px(14.0))
                            .object_fit(ObjectFit::Contain)
                            .flex_shrink_0(),
                    );
                }
                left = left.child(
                    div()
                        .text_size(px(12.0))
                        .text_color(theme::text_secondary())
                        .child(k),
                );

                div()
                    .w_full()
                    .py(px(4.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .border_b_1()
                    .border_color(theme::border_subtle())
                    .child(left)
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(col)
                            .child(v),
                    )
            };

            let mut stats_col = div()
                .w_full()
                .pt(px(8.0))
                .border_t_1()
                .border_color(theme::border_subtle())
                .flex()
                .flex_col();

            let mut conv_notes = Vec::new();
            if let Some(p) = &ch.combat_panel {
                let cr_over = p.crit_rate_pct > 100.0;
                let er_ok = p.er_pct >= ch.target_er_pct;
                conv_notes = p.conversion_notes.clone();

                // Core 6 stats vertically
                stats_col = stats_col
                    .child(stat_row(
                        None,
                        "生命".into(),
                        format!("{:.0}", p.hp),
                        theme::text_primary(),
                    ))
                    .child(stat_row(
                        None,
                        "攻击".into(),
                        format!("{:.0}", p.atk),
                        theme::text_primary(),
                    ))
                    .child(stat_row(
                        None,
                        "防御".into(),
                        format!("{:.0}", p.def),
                        theme::text_primary(),
                    ))
                    .child(stat_row(
                        None,
                        "暴击".into(),
                        format!("{:.1}%", p.crit_rate_pct),
                        if cr_over {
                            theme::danger()
                        } else {
                            theme::text_primary()
                        },
                    ))
                    .child(stat_row(
                        None,
                        "暴击伤害".into(),
                        format!("{:.1}%", p.crit_dmg_pct),
                        theme::text_primary(),
                    ))
                    .child(stat_row(
                        None,
                        "共鸣效率".into(),
                        format!("{:.1}%", p.er_pct),
                        if er_ok {
                            theme::success()
                        } else {
                            theme::warning()
                        },
                    ));

                // Extra non-zero damage bonuses (collapsible)
                let bonus_items: Vec<(Option<PathBuf>, String, f64)> = vec![
                    (
                        None,
                        format!("{}伤害加成", ch.element),
                        p.element_dmg_bonus_pct,
                    ),
                    (None, "普攻伤害加成".into(), p.basic_dmg_bonus_pct),
                    (None, "重击伤害加成".into(), p.heavy_dmg_bonus_pct),
                    (None, "共鸣技能伤害加成".into(), p.skill_dmg_bonus_pct),
                    (None, "共鸣解放伤害加成".into(), p.liberation_dmg_bonus_pct),
                ]
                .into_iter()
                .filter(|(_, _, v)| *v > 0.05)
                .collect();

                if !bonus_items.is_empty() {
                    if stats_expanded {
                        for (ic, bk, bv) in &bonus_items {
                            stats_col = stats_col.child(stat_row(
                                ic.clone(),
                                bk.clone(),
                                format!("{:.1}%", bv),
                                theme::accent_gold(),
                            ));
                        }
                    }

                    stats_col = stats_col.child(
                        div()
                            .id("btn-toggle-roster-stats")
                            .mt(px(4.0))
                            .py(px(4.0))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(4.0))
                            .hover(|st| st.bg(theme::surface()))
                            .text_size(px(11.0))
                            .text_color(theme::text_muted())
                            .child(if stats_expanded {
                                "收起属性 ▴".to_string()
                            } else {
                                format!("展开全部属性 (+{}) ▾", bonus_items.len())
                            })
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                this.state.update(cx, |st, cx| {
                                    st.roster_stats_expanded = !st.roster_stats_expanded;
                                    cx.notify();
                                });
                            })),
                    );
                }
            }

            let export_char_id = ch.character_id.clone();
            let mut hero_card = div()
                .flex_shrink_0()
                .p(px(16.0))
                .rounded(px(10.0))
                .bg(theme::surface_low())
                .border_1()
                .border_color(theme::border_subtle())
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(14.0))
                                .child(render_avatar(selected_portrait, &initial, 58.0, 8.0))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(5.0))
                                        .child(title_row)
                                        .child(weapon_row),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(16.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_baseline()
                                        .gap(px(5.0))
                                        .child(
                                            div()
                                                .text_size(px(24.0))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(theme::accent_gold())
                                                .child(format!("{:.1}", ch.total_score)),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme::color_for_grade(&ch.avg_grade))
                                                .child(ch.avg_grade.clone()),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("btn-export-card")
                                        .px(px(11.0))
                                        .py(px(6.0))
                                        .rounded(px(6.0))
                                        .cursor_pointer()
                                        .bg(theme::surface())
                                        .hover(|st| st.bg(theme::surface_high()))
                                        .border_1()
                                        .border_color(theme::border_strong())
                                        .text_size(px(12.0))
                                        .text_color(theme::text_primary())
                                        .child("导出长图")
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            let cid = export_char_id.clone();
                                            this.state.update(cx, |st, cx| {
                                                if let Some(card) = st
                                                    .roster
                                                    .iter()
                                                    .find(|c| c.character_id == cid)
                                                    .cloned()
                                                {
                                                    let out = PathBuf::from(format!(
                                                        "exports/{}_card.png",
                                                        card.character_id
                                                    ));
                                                    match crate::export::export_character_card_png(
                                                        &st.db,
                                                        &st.assets,
                                                        &card,
                                                        &out,
                                                    ) {
                                                        Ok(saved) => {
                                                            st.status_banner = format!(
                                                                "已导出练度长图 -> {}",
                                                                saved.display()
                                                            );
                                                        }
                                                        Err(e) => {
                                                            st.status_banner =
                                                                format!("导出失败: {}", e);
                                                        }
                                                    }
                                                    cx.notify();
                                                }
                                            });
                                        })),
                                ),
                        ),
                )
                .child(stats_col);

            // Active Self / Weapon / Sonata Buff Tags + Conversion Notes
            if !ch.self_buff_tags.is_empty() || !conv_notes.is_empty() {
                let mut tags_row = div().flex().flex_wrap().gap(px(6.0));
                for t in &ch.self_buff_tags {
                    tags_row = tags_row.child(
                        div()
                            .px(px(7.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .bg(theme::surface())
                            .text_size(px(10.0))
                            .text_color(theme::text_secondary())
                            .child(t.clone()),
                    );
                }
                for cn in &conv_notes {
                    tags_row = tags_row.child(
                        div()
                            .px(px(7.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .bg(theme::accent_gold_soft())
                            .text_size(px(10.0))
                            .text_color(theme::accent_gold())
                            .child(cn.clone()),
                    );
                }
                hero_card = hero_card.child(tags_row);
            }

            right_col = right_col.child(hero_card);

            // Vertically Stacked Echo Cards (Left basic info + Circular avatar | Right all substats)
            let mut echo_stack = div()
                .w_full()
                .flex_shrink_0()
                .flex()
                .flex_col()
                .gap(px(10.0));

            if ch.slots.is_empty() {
                echo_stack = echo_stack.child(
                    div()
                        .py(px(40.0))
                        .rounded(px(8.0))
                        .bg(theme::surface_low())
                        .border_1()
                        .border_color(theme::border_subtle())
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(12.0))
                        .text_color(theme::text_muted())
                        .child("尚未收录声骸 · 在游戏内浏览角色声骸页即可自动建档"),
                );
            } else {
                for (si, slot) in ch.slots.iter().enumerate() {
                    let icon = slot_icons.get(si).cloned().flatten();
                    echo_stack = echo_stack.child(render_horizontal_echo_card(slot, icon));
                }
            }

            right_col = right_col.child(echo_stack);
        }

        div().flex().size_full().child(left_col).child(right_col)
    }
}

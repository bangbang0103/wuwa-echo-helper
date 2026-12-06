//! Dashboard Teams Overview & Team Detail:
//! - Displays ONLY Team Combat Power (no echo average score)
//! - Team Detail shows ALL computed combat stats per member + 6-node Resonance Chain + circular echo icons
//! - Team Buffs: no enable checkbox; left-side stacked avatar trigger opens a scope-enforced multi-select dropdown
//!   (SelfOnly -> self only; TeammatesOnly -> cannot select self; AnyMember -> any member)

use std::path::PathBuf;

use gpui::{
    deferred, div, img, prelude::*, px, AnyElement, Context, Entity, FontWeight, IntoElement,
    ObjectFit, Render, Window,
};

use crate::ui::hud::{render_chain_nodes, render_element_icon};
use crate::ui::state::{AppState, BuffScope, DashboardTab, EchoSlotPreview};
use crate::ui::theme;

pub struct TeamsView {
    pub state: Entity<AppState>,
}

impl TeamsView {
    pub fn new(state: Entity<AppState>) -> Self {
        Self { state }
    }
}

fn circle_avatar(path: Option<PathBuf>, fallback: &str, size: f32) -> AnyElement {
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

fn render_avatar_stack(avatars: &[(Option<PathBuf>, String)], size: f32) -> AnyElement {
    if avatars.is_empty() {
        return div()
            .text_size(px(11.0))
            .text_color(theme::text_muted())
            .child("未选")
            .into_any_element();
    }
    let mut row = div().flex().items_center();
    for (i, (path, fallback)) in avatars.iter().enumerate() {
        let mut wrap = div()
            .rounded(px(size / 2.0 + 2.0))
            .border_2()
            .border_color(theme::surface_low())
            .child(circle_avatar(path.clone(), fallback, size));
        if i > 0 {
            wrap = wrap.ml(px(-8.0));
        }
        row = row.child(wrap);
    }
    row.into_any_element()
}

fn format_power(p: f64) -> String {
    let n = p.round() as i64;
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

impl Render for TeamsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = self.state.read(cx);
        let tab = s.active_tab;
        let open_dd = s.open_buff_dropdown;
        let team_stats_expanded = s.team_stats_expanded;

        match tab {
            DashboardTab::TeamDetail(idx) => {
                let team = s.teams.get(idx).cloned();
                let Some(team) = team else {
                    return div()
                        .text_size(px(13.0))
                        .text_color(theme::text_muted())
                        .child("未找到该配队")
                        .into_any_element();
                };

                struct MemberSnap {
                    cid: String,
                    name: String,
                    element: String,
                    elem_icon: Option<PathBuf>,
                    sequence: u8,
                    weapon_name: String,
                    avatar: Option<PathBuf>,
                    panel: Option<crate::scorer::CharacterCombatPanel>,
                    echoes: Vec<(EchoSlotPreview, Option<PathBuf>)>,
                }

                let members: Vec<MemberSnap> = team
                    .members
                    .iter()
                    .map(|cid| {
                        let ch = s.db.find_character(cid);
                        let name = ch.map(|c| c.name.clone()).unwrap_or_else(|| cid.clone());
                        let element = ch.map(|c| c.element.clone()).unwrap_or_default();
                        let elem_icon = s.assets.element_icon(&element);
                        let roster_m = s.roster.iter().find(|r| r.character_id == *cid);
                        let sequence = roster_m.map(|r| r.sequence).unwrap_or(0);
                        let weapon_name = roster_m
                            .map(|r| format!("{} {}阶", r.weapon_name, r.weapon_rank))
                            .unwrap_or_else(|| "默认武器".into());
                        let avatar = s.assets.character_circle(&s.db, cid);
                        let panel = team
                            .member_panels
                            .iter()
                            .find(|p| p.character_id == *cid)
                            .cloned();
                        let echoes = roster_m
                            .map(|r| {
                                r.slots
                                    .iter()
                                    .map(|sl| {
                                        let ic = s.assets.echo_icon(&s.db, &sl.echo_name);
                                        (sl.clone(), ic)
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();

                        MemberSnap {
                            cid: cid.clone(),
                            name,
                            element,
                            elem_icon,
                            sequence,
                            weapon_name,
                            avatar,
                            panel,
                            echoes,
                        }
                    })
                    .collect();

                struct BuffRowSnap {
                    bi: usize,
                    label: String,
                    source: String,
                    target_avs: Vec<(Option<PathBuf>, String)>,
                    /// Always lists all 3 team members: (cid, name, avatar, is_eligible, is_selected)
                    options: Vec<(String, String, Option<PathBuf>, bool, bool)>,
                }

                let buff_rows: Vec<BuffRowSnap> = team
                    .team_buffs
                    .iter()
                    .enumerate()
                    .map(|(bi, b)| {
                        let target_avs: Vec<(Option<PathBuf>, String)> = b
                            .target_members
                            .iter()
                            .map(|cid| {
                                let nm = s
                                    .db
                                    .find_character(cid)
                                    .map(|c| c.name.chars().next().unwrap_or('角').to_string())
                                    .unwrap_or_else(|| "角".into());
                                (s.assets.character_circle(&s.db, cid), nm)
                            })
                            .collect();

                        let options: Vec<(String, String, Option<PathBuf>, bool, bool)> = members
                            .iter()
                            .map(|m| {
                                let eligible = match b.scope {
                                    BuffScope::SelfOnly => m.cid == b.source_char_id,
                                    BuffScope::TeammatesOnly => m.cid != b.source_char_id,
                                    BuffScope::AnyMember => true,
                                };
                                let selected = b.target_members.iter().any(|t| t == &m.cid);
                                (
                                    m.cid.clone(),
                                    m.name.clone(),
                                    m.avatar.clone(),
                                    eligible,
                                    selected,
                                )
                            })
                            .collect();

                        BuffRowSnap {
                            bi,
                            label: b.label.clone(),
                            source: b.source_tag.clone(),
                            target_avs,
                            options,
                        }
                    })
                    .collect();

                // 3-Column Member Detail Cards (Vertical collapsible stats + Element icon + 6-ring chain + circular echoes)
                let mut member_row = div().flex().gap(px(12.0));
                for (mi, m) in members.into_iter().enumerate() {
                    let init = m.name.chars().next().unwrap_or('角').to_string();
                    let power_str = m
                        .panel
                        .as_ref()
                        .map(|p| format_power(p.combat_power))
                        .unwrap_or_else(|| "—".into());

                    let mut card = div()
                        .flex_1()
                        .min_w_0()
                        .p(px(14.0))
                        .rounded(px(8.0))
                        .bg(theme::surface_low())
                        .border_1()
                        .border_color(theme::border_subtle())
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(10.0))
                                        .child(circle_avatar(m.avatar, &init, 40.0))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap(px(3.0))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(6.0))
                                                        .child(render_element_icon(
                                                            m.elem_icon.clone(),
                                                            &m.element,
                                                            16.0,
                                                        ))
                                                        .child(
                                                            div()
                                                                .text_size(px(13.0))
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(theme::text_primary())
                                                                .child(m.name),
                                                        )
                                                        .child(render_chain_nodes(
                                                            m.sequence,
                                                            &m.element,
                                                            26.0,
                                                        )),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(10.0))
                                                        .text_color(theme::text_muted())
                                                        .child(m.weapon_name),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .items_end()
                                        .child(
                                            div()
                                                .text_size(px(10.0))
                                                .text_color(theme::text_muted())
                                                .child("个人战力"),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(14.0))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(theme::accent_gold())
                                                .child(power_str),
                                        ),
                                ),
                        );

                    // Vertical Collapsible Combat Stats (Default 6 core stats; toggle to expand non-zero bonuses)
                    if let Some(p) = &m.panel {
                        let stat_row = |icon: Option<PathBuf>, k: String, v: String, col: gpui::Hsla| {
                            let mut left = div().flex().items_center().gap(px(5.0));
                            if let Some(ic) = icon {
                                left = left.child(
                                    img(ic)
                                        .w(px(13.0))
                                        .h(px(13.0))
                                        .object_fit(ObjectFit::Contain)
                                        .flex_shrink_0(),
                                );
                            }
                            left = left.child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(theme::text_secondary())
                                    .child(k),
                            );
                            div()
                                .w_full()
                                .py(px(2.5))
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(left)
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(col)
                                        .child(v),
                                )
                        };

                        let mut stats_box = div()
                            .py(px(6.0))
                            .border_t_1()
                            .border_b_1()
                            .border_color(theme::border_subtle())
                            .flex()
                            .flex_col()
                            .gap(px(1.5))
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
                                theme::text_primary(),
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
                                theme::text_primary(),
                            ));

                        let elem_label = if p.element.is_empty() {
                            "属性伤害加成".to_string()
                        } else {
                            format!("{}伤害加成", p.element)
                        };
                        let bonus_pairs: Vec<(Option<PathBuf>, String, f64)> = vec![
                            (None, elem_label, p.element_dmg_bonus_pct),
                            (None, "普攻伤害加成".into(), p.basic_dmg_bonus_pct),
                            (None, "重击伤害加成".into(), p.heavy_dmg_bonus_pct),
                            (None, "共鸣技能伤害".into(), p.skill_dmg_bonus_pct),
                            (None, "共鸣解放伤害".into(), p.liberation_dmg_bonus_pct),
                        ]
                        .into_iter()
                        .filter(|(_, _, v)| *v > 0.05)
                        .collect();

                        if !bonus_pairs.is_empty() {
                            if team_stats_expanded {
                                for (ic, k, v) in &bonus_pairs {
                                    stats_box = stats_box.child(stat_row(
                                        ic.clone(),
                                        k.clone(),
                                        format!("{:.1}%", v),
                                        theme::accent_gold(),
                                    ));
                                }
                            }
                            stats_box = stats_box.child(
                                div()
                                    .id(("btn-toggle-team-stats", mi))
                                    .mt(px(2.0))
                                    .py(px(3.0))
                                    .cursor_pointer()
                                    .rounded(px(4.0))
                                    .hover(|st| st.bg(theme::surface()))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(10.0))
                                    .text_color(theme::text_muted())
                                    .child(if team_stats_expanded {
                                        "收起 ▴".to_string()
                                    } else {
                                        format!("展开加成 (+{}) ▾", bonus_pairs.len())
                                    })
                                    .on_click(cx.listener(|this, _ev, _window, cx| {
                                        this.state.update(cx, |st, cx| {
                                            st.team_stats_expanded = !st.team_stats_expanded;
                                            cx.notify();
                                        });
                                    })),
                            );
                        }

                        if !p.conversion_notes.is_empty() {
                            stats_box = stats_box.child(
                                div()
                                    .pt(px(2.0))
                                    .text_size(px(10.0))
                                    .text_color(theme::accent_gold())
                                    .child(p.conversion_notes.join(" · ")),
                            );
                        }
                        card = card.child(stats_box);
                    }

                    // Member Echoes (Circular echo icons)
                    let mut echo_col = div().flex().flex_col().gap(px(5.0));
                    if m.echoes.is_empty() {
                        echo_col = echo_col.child(
                            div()
                                .text_size(px(11.0))
                                .text_color(theme::text_muted())
                                .child("尚未录入声骸"),
                        );
                    } else {
                        for (sl, ic) in m.echoes {
                            echo_col = echo_col.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .min_w_0()
                                            .child(circle_avatar(ic, "声", 22.0))
                                            .child(
                                                div()
                                                    .text_size(px(11.0))
                                                    .text_color(theme::text_secondary())
                                                    .truncate()
                                                    .child(format!("{}C {}", sl.cost, sl.echo_name)),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::color_for_grade(&sl.grade))
                                            .flex_shrink_0()
                                            .child(format!("{:.1}", sl.score)),
                                    ),
                            );
                        }
                    }
                    card = card.child(echo_col);
                    member_row = member_row.child(card);
                }

                // Team Buffs List: NO checkbox; left stacked avatar opens scope-enforced multi-select dropdown!
                let mut buff_list = div()
                    .p(px(16.0))
                    .rounded(px(8.0))
                    .bg(theme::surface_low())
                    .border_1()
                    .border_color(theme::border_subtle())
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .pb(px(8.0))
                            .border_b_1()
                            .border_color(theme::border_subtle())
                            .text_size(px(13.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme::text_primary())
                            .child("词条加成管理"),
                    );

                for row in buff_rows {
                    let bi = row.bi;
                    let is_open = open_dd == Some((idx, bi));
                    let has_targets = !row.target_avs.is_empty();

                    // Transparent borderless trigger + floating vertical popover anchored below
                    let mut trigger_anchor = div()
                        .relative()
                        .child(
                            div()
                                .id(("team-buff-dd-btn", bi))
                                .w(px(86.0))
                                .h(px(28.0))
                                .px(px(4.0))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(render_avatar_stack(&row.target_avs, 20.0))
                                .child(
                                    div()
                                        .text_size(px(9.0))
                                        .text_color(theme::text_muted())
                                        .child(if is_open { "▴" } else { "▾" }),
                                )
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    this.state.update(cx, |st, cx| {
                                        if st.open_buff_dropdown == Some((idx, bi)) {
                                            st.open_buff_dropdown = None;
                                        } else {
                                            st.open_buff_dropdown = Some((idx, bi));
                                        }
                                        cx.notify();
                                    });
                                })),
                        );

                    if is_open {
                        let mut dd_menu = div()
                            .absolute()
                            .top(px(32.0))
                            .left(px(0.0))
                            .w(px(148.0))
                            .p(px(6.0))
                            .rounded(px(8.0))
                            .bg(theme::surface_high())
                            .shadow_lg()
                            .flex()
                            .flex_col()
                            .gap(px(4.0));

                        for (ci, (cid, cname, cav, is_eligible, is_selected)) in
                            row.options.into_iter().enumerate()
                        {
                            let init = cname.chars().next().unwrap_or('角').to_string();
                            if is_eligible {
                                let cid_click = cid.clone();
                                dd_menu = dd_menu.child(
                                    div()
                                        .id(("dd-opt", bi * 10 + ci))
                                        .w_full()
                                        .px(px(8.0))
                                        .py(px(6.0))
                                        .rounded(px(6.0))
                                        .cursor_pointer()
                                        .bg(if is_selected {
                                            theme::accent_gold_soft()
                                        } else {
                                            theme::surface()
                                        })
                                        .hover(|st| st.bg(theme::surface_highest()))
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(7.0))
                                                .min_w_0()
                                                .child(circle_avatar(cav, &init, 18.0))
                                                .child(
                                                    div()
                                                        .text_size(px(11.5))
                                                        .text_color(if is_selected {
                                                            theme::accent_gold()
                                                        } else {
                                                            theme::text_primary()
                                                        })
                                                        .truncate()
                                                        .child(cname),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(10.0))
                                                .text_color(theme::accent_gold())
                                                .child(if is_selected { "✓" } else { "" }),
                                        )
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            let target_id = cid_click.clone();
                                            this.state.update(cx, |st, cx| {
                                                st.toggle_team_buff_member(idx, bi, &target_id);
                                                cx.notify();
                                            });
                                        })),
                                );
                            } else {
                                dd_menu = dd_menu.child(
                                    div()
                                        .w_full()
                                        .px(px(8.0))
                                        .py(px(6.0))
                                        .rounded(px(6.0))
                                        .bg(theme::surface_low())
                                        .opacity(0.32)
                                        .flex()
                                        .items_center()
                                        .gap(px(7.0))
                                        .child(circle_avatar(cav, &init, 18.0))
                                        .child(
                                            div()
                                                .text_size(px(11.5))
                                                .text_color(theme::text_muted())
                                                .truncate()
                                                .child(cname),
                                        ),
                                );
                            }
                        }

                        trigger_anchor =
                            trigger_anchor.child(deferred(dd_menu).with_priority(10));
                    }

                    buff_list = buff_list.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .py(px(6.0))
                            .px(px(6.0))
                            .rounded(px(6.0))
                            .hover(|st| st.bg(theme::surface()))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(12.0))
                                    .child(trigger_anchor)
                                    // Buff Description
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(if has_targets {
                                                theme::text_primary()
                                            } else {
                                                theme::text_muted()
                                            })
                                            .child(row.label),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(theme::text_muted())
                                    .child(row.source),
                            ),
                    );
                }

                div()
                    .id("team-detail-scroll")
                    .size_full()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .pr(px(4.0))
                    // Header: Back + Team Name + ONLY Team Total Combat Power
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(12.0))
                                    .child(
                                        div()
                                            .id("btn-back-teams")
                                            .px(px(10.0))
                                            .py(px(5.0))
                                            .rounded(px(6.0))
                                            .cursor_pointer()
                                            .bg(theme::surface_low())
                                            .hover(|st| st.bg(theme::surface()))
                                            .border_1()
                                            .border_color(theme::border_subtle())
                                            .text_size(px(12.0))
                                            .text_color(theme::text_secondary())
                                            .child("返回")
                                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                                this.state.update(cx, |st, cx| {
                                                    st.open_buff_dropdown = None;
                                                    st.active_tab = DashboardTab::Teams;
                                                    cx.notify();
                                                });
                                            })),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(17.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme::text_primary())
                                            .child(team.name),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_baseline()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(theme::text_muted())
                                            .child("队伍总战力"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(22.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme::accent_gold())
                                            .child(format_power(team.team_combat_power)),
                                    ),
                            ),
                    )
                    .child(member_row)
                    .child(buff_list)
                    .into_any_element()
            }
            _ => {
                // Teams Overview — NO subtitles, ONLY Team Total Combat Power
                let mut grid = div().flex().flex_wrap().gap(px(14.0));
                for (ti, team) in s.teams.iter().enumerate() {
                    let mut avatars = div().flex().items_center().justify_around().gap(px(12.0));
                    for cid in &team.members {
                        let name = s
                            .db
                            .find_character(cid)
                            .map(|c| c.name.as_str())
                            .unwrap_or(cid);
                        let init = name.chars().next().unwrap_or('角').to_string();
                        let av = s.assets.character_circle(&s.db, cid);
                        avatars = avatars.child(
                            div()
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(px(5.0))
                                .child(circle_avatar(av, &init, 56.0))
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(theme::text_secondary())
                                        .child(name.to_string()),
                                ),
                        );
                    }

                    grid = grid.child(
                        div()
                            .id(("team-card", ti))
                            .w(px(286.0))
                            .p(px(16.0))
                            .rounded(px(10.0))
                            .cursor_pointer()
                            .bg(theme::surface_low())
                            .hover(|st| st.bg(theme::surface()))
                            .border_1()
                            .border_color(theme::border_subtle())
                            .flex()
                            .flex_col()
                            .gap(px(14.0))
                            .child(avatars)
                            .child(
                                div()
                                    .pt(px(10.0))
                                    .border_t_1()
                                    .border_color(theme::border_subtle())
                                    .flex()
                                    .items_baseline()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::text_primary())
                                            .child(team.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(14.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme::accent_gold())
                                            .child(format_power(team.team_combat_power)),
                                    ),
                            )
                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                this.state.update(cx, |st, cx| {
                                    st.open_buff_dropdown = None;
                                    st.active_tab = DashboardTab::TeamDetail(ti);
                                    cx.notify();
                                });
                            })),
                    );
                }

                div()
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .size_full()
                    .child(
                        div()
                            .text_size(px(16.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::text_primary())
                            .child("配队总评"),
                    )
                    .child(grid)
                    .into_any_element()
            }
        }
    }
}

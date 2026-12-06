//! Main GPUI Dashboard shell + dual-window HUD overlay launcher.
//! Unified Matte Obsidian + Champagne Gold visual language.

use gpui::{
    div, prelude::*, px, size, App, Bounds, Context, Entity, FontWeight, IntoElement, Render,
    Window, WindowBackgroundAppearance, WindowBounds, WindowKind, WindowOptions,
};

use crate::ui::dashboard_backpack::BackpackView;
use crate::ui::dashboard_roster::RosterView;
use crate::ui::dashboard_sync::SyncHistoryView;
use crate::ui::dashboard_teams::TeamsView;
use crate::ui::hud::HudView;
use crate::ui::state::{AppState, DashboardTab};
use crate::ui::theme;

pub struct DashboardShell {
    state: Entity<AppState>,
    roster_view: Entity<RosterView>,
    backpack_view: Entity<BackpackView>,
    teams_view: Entity<TeamsView>,
    sync_view: Entity<SyncHistoryView>,
}

impl DashboardShell {
    pub fn new(state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        let roster_view = cx.new(|_| RosterView::new(state.clone()));
        let backpack_view = cx.new(|_| BackpackView::new(state.clone()));
        let teams_view = cx.new(|_| TeamsView::new(state.clone()));
        let sync_view = cx.new(|_| SyncHistoryView::new(state.clone()));
        Self {
            state,
            roster_view,
            backpack_view,
            teams_view,
            sync_view,
        }
    }

    pub fn open_hud_window(state: Entity<AppState>, cx: &mut App) {
        let bounds = Bounds::centered(None, size(px(356.0), px(480.0)), cx);
        let _ = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: None,
                window_background: WindowBackgroundAppearance::Blurred,
                kind: WindowKind::PopUp,
                ..Default::default()
            },
            |_, cx| cx.new(|_| HudView::new(state.clone())),
        );
    }
}

impl Render for DashboardShell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state_read = self.state.read(cx);
        let active_tab = state_read.active_tab;
        let status_banner = state_read.status_banner.clone();
        let roster_count = state_read.roster.len();
        let backpack_count = state_read.backpack_echoes.len();
        let team_count = state_read.teams.len();
        let sync_count = state_read.sync_logs.len();

        let nav_item = |id: &'static str,
                        label: &'static str,
                        count: usize,
                        active: bool,
                        target: DashboardTab| {
            div()
                .id(id)
                .flex()
                .items_center()
                .justify_between()
                .px(px(12.0))
                .py(px(9.0))
                .rounded(px(6.0))
                .cursor_pointer()
                .bg(if active { theme::surface() } else { theme::bg_lowest() })
                .hover(|s| s.bg(theme::surface_low()))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            div()
                                .w(px(2.0))
                                .h(px(14.0))
                                .rounded(px(1.0))
                                .bg(if active {
                                    theme::accent_gold()
                                } else {
                                    theme::bg_lowest()
                                }),
                        )
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(if active {
                                    FontWeight::MEDIUM
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_color(if active {
                                    theme::text_primary()
                                } else {
                                    theme::text_secondary()
                                })
                                .child(label),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(theme::text_muted())
                        .child(count.to_string()),
                )
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    this.state.update(cx, |s, cx| {
                        s.active_tab = target;
                        cx.notify();
                    });
                }))
        };

        let is_teams = matches!(active_tab, DashboardTab::Teams | DashboardTab::TeamDetail(_));

        div()
            .flex()
            .size_full()
            .bg(theme::bg_base())
            .text_color(theme::text_primary())
            // Left Matte Rail
            .child(
                div()
                    .w(px(204.0))
                    .h_full()
                    .flex()
                    .flex_col()
                    .justify_between()
                    .bg(theme::bg_lowest())
                    .border_r_1()
                    .border_color(theme::border_subtle())
                    .px(px(14.0))
                    .py(px(20.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .px(px(10.0))
                                    .pb(px(18.0))
                                    .mb(px(8.0))
                                    .border_b_1()
                                    .border_color(theme::border_subtle())
                                    .child(
                                        div()
                                            .text_size(px(15.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme::text_primary())
                                            .child("声骸管家"),
                                    )
                                    .child(
                                        div()
                                            .mt(px(2.0))
                                            .text_size(px(11.0))
                                            .text_color(theme::text_muted())
                                            .child("Wuthering Waves"),
                                    ),
                            )
                            .child(nav_item(
                                "nav-roster",
                                "角色练度",
                                roster_count,
                                active_tab == DashboardTab::Roster,
                                DashboardTab::Roster,
                            ))
                            .child(nav_item(
                                "nav-backpack",
                                "声骸背包",
                                backpack_count,
                                active_tab == DashboardTab::Backpack,
                                DashboardTab::Backpack,
                            ))
                            .child(nav_item(
                                "nav-teams",
                                "配队总评",
                                team_count,
                                is_teams,
                                DashboardTab::Teams,
                            ))
                            .child(nav_item(
                                "nav-sync",
                                "同步记录",
                                sync_count,
                                active_tab == DashboardTab::SyncHistory,
                                DashboardTab::SyncHistory,
                            )),
                    )
                    // Bottom Actions (Restrained ghost controls)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .pt(px(14.0))
                            .border_t_1()
                            .border_color(theme::border_subtle())
                            .child(
                                div()
                                    .id("btn-open-hud")
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .py(px(8.0))
                                    .rounded(px(6.0))
                                    .cursor_pointer()
                                    .bg(theme::surface_low())
                                    .hover(|s| s.bg(theme::surface()))
                                    .border_1()
                                    .border_color(theme::border_strong())
                                    .text_size(px(12.0))
                                    .text_color(theme::text_primary())
                                    .child("弹出 HUD 浮层")
                                    .on_click(cx.listener(|this, _ev, _window, cx| {
                                        let st = this.state.clone();
                                        Self::open_hud_window(st, cx);
                                    })),
                            )
                            .child(
                                div()
                                    .id("btn-run-ocr")
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .py(px(8.0))
                                    .rounded(px(6.0))
                                    .cursor_pointer()
                                    .bg(theme::accent_gold_soft())
                                    .hover(|s| s.bg(theme::surface_high()))
                                    .border_1()
                                    .border_color(theme::border_active())
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme::accent_gold())
                                    .child("实测下一张截图")
                                    .on_click(cx.listener(|this, _ev, _window, cx| {
                                        this.state.update(cx, |s, cx| {
                                            s.run_next_sample_ocr();
                                            cx.notify();
                                        });
                                    })),
                            ),
                    ),
            )
            // Main Canvas + Quiet Footer
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex_1()
                            .overflow_hidden()
                            .px(px(28.0))
                            .py(px(24.0))
                            .child(match active_tab {
                                DashboardTab::Roster => self.roster_view.clone().into_any_element(),
                                DashboardTab::Backpack => {
                                    self.backpack_view.clone().into_any_element()
                                }
                                DashboardTab::Teams | DashboardTab::TeamDetail(_) => {
                                    self.teams_view.clone().into_any_element()
                                }
                                DashboardTab::SyncHistory => {
                                    self.sync_view.clone().into_any_element()
                                }
                            }),
                    )
                    .child(
                        div()
                            .h(px(30.0))
                            .px(px(20.0))
                            .flex()
                            .items_center()
                            .justify_between()
                            .bg(theme::bg_lowest())
                            .border_t_1()
                            .border_color(theme::border_subtle())
                            .text_size(px(11.0))
                            .text_color(theme::text_muted())
                            .child(status_banner)
                            .child("Alt 临时解锁浮层 · Alt+M 呼出主面板"),
                    ),
            )
    }
}

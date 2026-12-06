//! Dashboard Sync History view — clean flat table with character circular avatars.

use std::path::PathBuf;

use gpui::{
    div, img, prelude::*, px, AnyElement, Context, Entity, FontWeight, IntoElement, ObjectFit,
    Render, Window,
};

use crate::ui::state::AppState;
use crate::ui::theme;

pub struct SyncHistoryView {
    pub state: Entity<AppState>,
}

impl SyncHistoryView {
    pub fn new(state: Entity<AppState>) -> Self {
        Self { state }
    }
}

fn render_char_av(path: Option<PathBuf>, name: &str) -> AnyElement {
    let init = name.chars().next().unwrap_or('角').to_string();
    match path {
        Some(p) => img(p)
            .w(px(26.0))
            .h(px(26.0))
            .rounded(px(13.0))
            .object_fit(ObjectFit::Cover)
            .flex_shrink_0()
            .into_any_element(),
        None => div()
            .size(px(26.0))
            .rounded(px(13.0))
            .bg(theme::surface())
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(10.0))
            .text_color(theme::text_muted())
            .child(init)
            .into_any_element(),
    }
}

impl Render for SyncHistoryView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = self.state.read(cx);
        let logs: Vec<_> = s
            .sync_logs
            .iter()
            .map(|item| {
                let av = s.assets.character_circle(&s.db, &item.character_name);
                (item.clone(), av)
            })
            .collect();

        let mut table = div()
            .rounded(px(10.0))
            .bg(theme::surface_low())
            .border_1()
            .border_color(theme::border_subtle())
            .flex()
            .flex_col();

        if logs.is_empty() {
            table = table.child(
                div()
                    .py(px(40.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.0))
                    .text_color(theme::text_muted())
                    .child("暂无同步记录"),
            );
        } else {
            for (idx, (item, av)) in logs.into_iter().enumerate() {
                let status_color = match item.status.as_str() {
                    "已入库" | "已收藏" => theme::success(),
                    "待清理" => theme::warning(),
                    _ => theme::text_muted(),
                };
                let mut row = div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(16.0))
                    .py(px(11.0))
                    .gap(px(14.0));
                if idx > 0 {
                    row = row.border_t_1().border_color(theme::border_subtle());
                }
                table = table.child(
                    row.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .min_w_0()
                            .child(
                                div()
                                    .w(px(58.0))
                                    .text_size(px(11.0))
                                    .text_color(theme::text_muted())
                                    .child(item.timestamp),
                            )
                            .child(render_char_av(av, &item.character_name))
                            .child(
                                div()
                                    .w(px(56.0))
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme::text_primary())
                                    .child(item.character_name),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(theme::text_secondary())
                                    .truncate()
                                    .child(item.summary),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .flex_shrink_0()
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(theme::text_muted())
                                    .child(item.page_type),
                            )
                            .child(
                                div()
                                    .w(px(56.0))
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(status_color)
                                    .child(item.status),
                            ),
                    ),
                );
            }
        }

        div()
            .flex()
            .flex_col()
            .gap(px(18.0))
            .size_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(18.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::text_primary())
                            .child("无感同步记录"),
                    )
                    .child(
                        div()
                            .id("btn-clear-ephemeral")
                            .px(px(12.0))
                            .py(px(6.0))
                            .rounded(px(6.0))
                            .cursor_pointer()
                            .bg(theme::surface_low())
                            .hover(|st| st.bg(theme::surface()))
                            .border_1()
                            .border_color(theme::border_subtle())
                            .text_size(px(12.0))
                            .text_color(theme::text_secondary())
                            .child("清理未装备缓存")
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                this.state.update(cx, |st, cx| {
                                    st.sync_logs.retain(|l| l.status == "已入库" || l.status == "已收藏");
                                    st.status_banner = "已清理未装备声骸缓存记录".into();
                                    cx.notify();
                                });
                            })),
                    ),
            )
            .child(table)
    }
}

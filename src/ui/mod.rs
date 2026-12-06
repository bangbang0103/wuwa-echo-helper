//! Pure Rust GPUI frontend module (HUD Overlay + Tray Dashboard).

pub mod app;
pub mod dashboard_backpack;
pub mod dashboard_roster;
pub mod dashboard_sync;
pub mod dashboard_teams;
pub mod hud;
pub mod state;
pub mod theme;

use gpui::{px, size, AppContext, Application, Bounds, WindowBounds, WindowOptions};

use crate::ui::app::DashboardShell;
use crate::ui::state::AppState;

/// Launches the dual-window GPUI desktop application (Dashboard + floating HUD Overlay).
pub fn run_gpui_app() {
    Application::new().run(|cx| {
        let state = cx.new(|_| AppState::load_default());

        // 1. Open main Dashboard window
        let dash_bounds = Bounds::centered(None, size(px(1180.0), px(760.0)), cx);
        let dash_state = state.clone();
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(dash_bounds)),
                ..Default::default()
            },
            |_, cx| cx.new(|cx| DashboardShell::new(dash_state, cx)),
        )
        .expect("failed to open Dashboard window");

        // 2. Open floating translucent HUD Overlay window simultaneously
        DashboardShell::open_hud_window(state, cx);

        cx.activate(true);
    });
}

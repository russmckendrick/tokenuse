use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

#[cfg(not(target_os = "macos"))]
use tauri::tray::{MouseButton, MouseButtonState, TrayIconEvent};
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
    AppHandle, Manager, Monitor, PhysicalPosition, Rect, RunEvent, Runtime, Theme, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tokenuse::{
    app::{App, AppStatus, StatusTone},
    copy, runtime,
};

mod commands;
mod ids;
#[cfg(target_os = "macos")]
mod mac_popover;
mod mcp_http;
mod menu;
mod notifications;
mod snapshot;
mod state;
mod updates;

use menu::desktop_menu;
use notifications::send_background_alert;
use state::{is_quitting, mark_quitting, CommandError, CommandResult, DesktopState, SharedState};

const MAIN_WINDOW_LABEL: &str = "main";
const TRAY_POPOVER_LABEL: &str = "tray-popover";
const TRAY_POPOVER_WIDTH: f64 = 424.0;
const TRAY_POPOVER_HEIGHT: f64 = 608.0;

pub(crate) fn restore_main_window<R: Runtime>(app_handle: &AppHandle<R>) {
    if let Some(window) = app_handle.get_webview_window(MAIN_WINDOW_LABEL) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

pub(crate) fn hide_tray_popover_window<R: Runtime>(app_handle: &AppHandle<R>) -> CommandResult<()> {
    #[cfg(target_os = "macos")]
    app_handle
        .run_on_main_thread(mac_popover::close)
        .map_err(|e| CommandError::Tokenuse(e.to_string()))?;
    if let Some(window) = app_handle.get_webview_window(TRAY_POPOVER_LABEL) {
        window
            .hide()
            .map_err(|e| CommandError::Tokenuse(e.to_string()))?;
    }
    Ok(())
}

/// Hiding the Dock icon finishes asynchronously and can deactivate the app
/// after its window has taken focus. macOS doesn't report completion, so check
/// for half a second and take focus back if it was lost.
#[cfg(target_os = "macos")]
fn keep_focus_after_hiding_dock_icon<R: Runtime>(app_handle: AppHandle<R>) {
    std::thread::spawn(move || {
        for _ in 0..5 {
            std::thread::sleep(Duration::from_millis(100));
            let main = app_handle.clone();
            let _ = app_handle.run_on_main_thread(move || {
                if let Some(window) = main.get_webview_window(MAIN_WINDOW_LABEL) {
                    if !window.is_focused().unwrap_or(true) {
                        let _ = window.set_focus();
                    }
                }
            });
        }
    });
}

fn handle_run_event<R: Runtime>(app_handle: &AppHandle<R>, event: RunEvent) {
    #[cfg(target_os = "macos")]
    if matches!(event, RunEvent::Reopen { .. }) {
        // Launch Services turns a running app back into a foreground app when
        // Spotlight, `open` or a launcher such as Stream Deck opens it again.
        // That restores a hidden Dock icon, so hide it before showing the window.
        let dock_hidden = app_handle.state::<SharedState>().dock_hidden();
        if dock_hidden {
            let _ = app_handle.set_dock_visibility(false);
        }
        restore_main_window(app_handle);
        if dock_hidden {
            keep_focus_after_hiding_dock_icon(app_handle.clone());
        }
    }

    #[cfg(not(target_os = "macos"))]
    let _ = (app_handle, event);
}

fn setup_desktop_runtime<R: Runtime>(
    app: &mut tauri::App<R>,
    state: SharedState,
) -> tauri::Result<()> {
    let usage_items = setup_tray(app)?;
    let handle = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        let result = tauri::async_runtime::spawn_blocking(|| {
            let startup = runtime::load_startup().map_err(|e| e.to_string())?;
            Ok(App::with_runtime(
                startup.source,
                startup.status,
                startup.settings,
                startup.paths,
                startup.currency_table,
                startup.initial_refresh_delay,
                startup.refresh_source,
            ))
        })
        .await
        .unwrap_or_else(|e| Err(e.to_string()));
        let mut backend = match result {
            Ok(backend) => backend,
            Err(error) => {
                let _ = state.app.set(Err(error));
                return;
            }
        };
        let main = handle.clone();
        let ready = state.clone();
        // Apply native window preferences on the UI thread before answering
        // the first snapshot. Never expose an interim sample dashboard.
        if let Err(error) = handle.run_on_main_thread(move || {
            if ready.quitting() {
                let _ = ready.app.set(Err(copy::copy().actions.quit_app.clone()));
                return;
            }
            apply_saved_desktop_settings(&main, &mut backend);
            start_mcp_http_if_enabled(&mut backend);
            let _ = ready.app.set(Ok(Mutex::new(backend)));
            spawn_background_monitor(main, ready, usage_items);
        }) {
            let _ = state.app.set(Err(error.to_string()));
        }
    });
    Ok(())
}

fn start_mcp_http_if_enabled(app: &mut App) {
    let mcp = &app.settings.mcp;
    if !mcp.http_enabled {
        return;
    }
    if let Err(e) = mcp_http::start(mcp.http_port) {
        app.status = Some(AppStatus::new(e.to_string(), StatusTone::Warning));
    }
}

fn setup_tray<R: Runtime>(app: &mut tauri::App<R>) -> tauri::Result<[MenuItem<R>; 2]> {
    let summary = MenuItem::with_id(
        app,
        "summary",
        &copy::copy().desktop.menu_loading,
        false,
        None::<&str>,
    )?;
    let tokens = MenuItem::with_id(app, "tokens", "…", false, None::<&str>)?;
    let divider = PredefinedMenuItem::separator(app)?;
    let quick = MenuItem::with_id(
        app,
        "quick-view",
        &copy::copy().desktop.quick,
        true,
        None::<&str>,
    )?;
    let show_item = MenuItem::with_id(
        app,
        "show",
        copy::copy().actions.show_app.as_str(),
        true,
        None::<&str>,
    )?;
    let quit_item = MenuItem::with_id(
        app,
        "quit",
        copy::copy().actions.quit_app.as_str(),
        true,
        None::<&str>,
    )?;
    let separator = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(
        app,
        &[
            &summary, &tokens, &divider, &quick, &show_item, &separator, &quit_item,
        ],
    )?;

    let builder = TrayIconBuilder::with_id("usage")
        .icon(tray_icon()?)
        .icon_as_template(cfg!(target_os = "macos"))
        .tooltip(copy::copy().brand.name.as_str())
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "quick-view" => {
                let _ = quick_view(app);
            }
            "show" => restore_main_window(app),
            "quit" => {
                mark_quitting(app);
                app.exit(0);
            }
            _ => {}
        });

    #[cfg(target_os = "macos")]
    mac_popover::install(builder, app)?;

    #[cfg(not(target_os = "macos"))]
    builder
        .on_tray_icon_event(|tray, event| match event {
            TrayIconEvent::Click {
                position,
                rect,
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } => {
                let _ = toggle_tray_popover(tray.app_handle(), position, rect);
            }
            TrayIconEvent::Click {
                button: MouseButton::Right,
                button_state: MouseButtonState::Down,
                ..
            } => {
                // The native tray opens the menu itself. Dismiss Quick View
                // without toggling it back on when the button is released.
                let _ = hide_tray_popover_window(tray.app_handle());
            }
            _ => {}
        })
        .build(app)?
        .with_inner_tray_icon(|icon| icon.set_show_menu_on_right_click(true))?;

    Ok([summary, tokens])
}

fn quick_view<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let rect = app
        .tray_by_id("usage")
        .and_then(|icon| icon.rect().ok().flatten())
        .unwrap_or_default();
    toggle_tray_popover(app, app.cursor_position().unwrap_or_default(), rect)
}

fn toggle_tray_popover<R: Runtime>(
    app_handle: &AppHandle<R>,
    position: PhysicalPosition<f64>,
    rect: Rect,
) -> tauri::Result<()> {
    let window = match app_handle.get_webview_window(TRAY_POPOVER_LABEL) {
        Some(window) => window,
        None => create_tray_popover_window(app_handle)?,
    };

    #[cfg(target_os = "macos")]
    if let Some(tray) = app_handle.tray_by_id("usage") {
        return mac_popover::toggle(&window, tray);
    }

    if window.is_visible().unwrap_or(false) {
        window.hide()?;
        return Ok(());
    }

    position_tray_popover(&window, app_handle, position, rect)?;
    window.show()?;
    window.set_focus()?;
    Ok(())
}

fn create_tray_popover_window<R: Runtime>(
    app_handle: &AppHandle<R>,
) -> tauri::Result<WebviewWindow<R>> {
    WebviewWindowBuilder::new(
        app_handle,
        TRAY_POPOVER_LABEL,
        WebviewUrl::App("index.html".into()),
    )
    .title(copy::copy().brand.name.as_str())
    .inner_size(TRAY_POPOVER_WIDTH, TRAY_POPOVER_HEIGHT)
    .min_inner_size(TRAY_POPOVER_WIDTH, TRAY_POPOVER_HEIGHT)
    .max_inner_size(TRAY_POPOVER_WIDTH, TRAY_POPOVER_HEIGHT)
    .resizable(false)
    .maximizable(false)
    .minimizable(false)
    .decorations(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .visible(false)
    .focused(false)
    .theme(Some(Theme::Dark))
    .shadow(true)
    .build()
}

fn position_tray_popover<R: Runtime>(
    window: &WebviewWindow<R>,
    app_handle: &AppHandle<R>,
    position: PhysicalPosition<f64>,
    rect: Rect,
) -> tauri::Result<()> {
    let monitors = app_handle.available_monitors()?;
    let Some(monitor) = tray_anchor_monitor(&monitors, rect, position) else {
        window.set_position(PhysicalPosition::new(
            position.x.round() as i32,
            position.y.round() as i32,
        ))?;
        return Ok(());
    };

    let scale = monitor.scale_factor();
    let work_area = monitor.work_area();
    let work_x = f64::from(work_area.position.x);
    let work_y = f64::from(work_area.position.y);
    let work_width = f64::from(work_area.size.width);
    let work_height = f64::from(work_area.size.height);
    let popover_width = TRAY_POPOVER_WIDTH * scale;
    let popover_height = TRAY_POPOVER_HEIGHT * scale;
    let margin = 8.0 * scale;
    let offset = 10.0 * scale;
    let anchor = tray_anchor_physical(rect, position, scale);
    let anchor = if monitor_contains(monitor, anchor) {
        anchor
    } else {
        position
    };

    let x = clamp(
        anchor.x - (popover_width / 2.0),
        work_x + margin,
        work_x + work_width - popover_width - margin,
    );
    let y = if anchor.y < work_y + (work_height / 2.0) {
        anchor.y + offset
    } else {
        anchor.y - popover_height - offset
    };
    let y = clamp(
        y,
        work_y + margin,
        work_y + work_height - popover_height - margin,
    );

    window.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32))?;
    Ok(())
}

fn tray_anchor_monitor(
    monitors: &[Monitor],
    rect: Rect,
    position: PhysicalPosition<f64>,
) -> Option<&Monitor> {
    monitors
        .iter()
        .find(|monitor| {
            let anchor = tray_anchor_physical(rect, position, monitor.scale_factor());
            monitor_contains(monitor, anchor)
        })
        .or_else(|| {
            monitors
                .iter()
                .find(|monitor| monitor_contains(monitor, position))
        })
        .or_else(|| closest_monitor(monitors, position))
}

fn tray_anchor_physical(
    rect: Rect,
    fallback: PhysicalPosition<f64>,
    scale_factor: f64,
) -> PhysicalPosition<f64> {
    let position = rect.position.to_physical::<f64>(scale_factor);
    let size = rect.size.to_physical::<f64>(scale_factor);
    if size.width <= 0.0 || size.height <= 0.0 {
        return fallback;
    }
    PhysicalPosition::new(
        position.x + (size.width / 2.0),
        position.y + (size.height / 2.0),
    )
}

fn monitor_contains(monitor: &Monitor, point: PhysicalPosition<f64>) -> bool {
    // Tray icons are outside the work area. Use the entire display to
    // identify their monitor and reserve the work area for placement.
    let x = f64::from(monitor.position().x);
    let y = f64::from(monitor.position().y);
    let width = f64::from(monitor.size().width);
    let height = f64::from(monitor.size().height);
    point.x >= x && point.x <= x + width && point.y >= y && point.y <= y + height
}

fn closest_monitor(monitors: &[Monitor], point: PhysicalPosition<f64>) -> Option<&Monitor> {
    monitors.iter().min_by(|a, b| {
        monitor_distance_squared(a, point)
            .partial_cmp(&monitor_distance_squared(b, point))
            .unwrap_or(std::cmp::Ordering::Equal)
    })
}

fn monitor_distance_squared(monitor: &Monitor, point: PhysicalPosition<f64>) -> f64 {
    let work_area = monitor.work_area();
    let x = f64::from(work_area.position.x);
    let y = f64::from(work_area.position.y);
    let width = f64::from(work_area.size.width);
    let height = f64::from(work_area.size.height);
    let dx = if point.x < x {
        x - point.x
    } else if point.x > x + width {
        point.x - (x + width)
    } else {
        0.0
    };
    let dy = if point.y < y {
        y - point.y
    } else if point.y > y + height {
        point.y - (y + height)
    } else {
        0.0
    };
    dx.mul_add(dx, dy * dy)
}

fn clamp(value: f64, min: f64, max: f64) -> f64 {
    if max < min {
        min
    } else {
        value.clamp(min, max)
    }
}

fn apply_saved_desktop_settings<R: Runtime>(app_handle: &AppHandle<R>, app: &mut App) {
    let settings = &app.settings.desktop;
    let mut notices = Vec::new();
    if let Err(e) = sync_open_at_login(app_handle, settings.open_at_login) {
        notices.push(e.to_string());
    }
    if let Err(e) = apply_dock_or_taskbar_icon(app_handle, settings.show_dock_or_taskbar_icon) {
        notices.push(e.to_string());
    }

    if !notices.is_empty() {
        app.status = Some(AppStatus::new(notices.join(" · "), StatusTone::Warning));
    }
}

pub(crate) fn sync_open_at_login<R: Runtime>(
    app_handle: &AppHandle<R>,
    enabled: bool,
) -> CommandResult<()> {
    let autostart = app_handle.autolaunch();
    let result = if enabled {
        autostart.enable()
    } else {
        autostart.disable()
    };
    result.map_err(|e| {
        CommandError::Tokenuse(copy::template(
            &copy::copy().status.open_at_login_failed,
            &[("error", e.to_string())],
        ))
    })
}

pub(crate) fn apply_dock_or_taskbar_icon<R: Runtime>(
    app_handle: &AppHandle<R>,
    visible: bool,
) -> CommandResult<()> {
    #[cfg(target_os = "macos")]
    {
        let focused = app_handle
            .get_webview_window(MAIN_WINDOW_LABEL)
            .is_some_and(|window| window.is_focused().unwrap_or(false));
        app_handle.set_dock_visibility(visible).map_err(|e| {
            CommandError::Tokenuse(copy::template(
                &copy::copy().status.dock_visibility_failed,
                &[("error", e.to_string())],
            ))
        })?;
        app_handle.state::<SharedState>().set_dock_hidden(!visible);
        if focused && !visible {
            keep_focus_after_hiding_dock_icon(app_handle.clone());
        }
    }

    #[cfg(not(target_os = "macos"))]
    if let Some(window) = app_handle.get_webview_window(MAIN_WINDOW_LABEL) {
        window.set_skip_taskbar(!visible).map_err(|e| {
            CommandError::Tokenuse(copy::template(
                &copy::copy().status.taskbar_visibility_failed,
                &[("error", e.to_string())],
            ))
        })?;
    }

    Ok(())
}

fn tray_icon() -> tauri::Result<tauri::image::Image<'static>> {
    #[cfg(target_os = "macos")]
    const TRAY_ICON: &[u8] = include_bytes!("../icons/tray-menubar.png");
    #[cfg(not(target_os = "macos"))]
    const TRAY_ICON: &[u8] = include_bytes!("../icons/tray-system.png");

    tauri::image::Image::from_bytes(TRAY_ICON)
}

fn menu_usage(snapshot: &snapshot::TraySnapshot) -> [String; 2] {
    let s = &snapshot.dashboard.summary;
    let c = snapshot.copy;
    let mut period = c.periods.today.clone();
    if snapshot.sample {
        period.push_str(&format!(" · {}", c.status.sample_data));
    }
    [
        copy::template(
            &c.desktop.menu_summary,
            &[
                ("period", period),
                ("cost", s.cost.into()),
                ("calls", s.calls.into()),
            ],
        ),
        copy::template(
            &c.desktop.menu_tokens,
            &[
                ("input", s.input.into()),
                ("output", s.output.into()),
                ("cache", s.cache_hit.into()),
            ],
        ),
    ]
}

fn spawn_background_monitor<R: Runtime>(
    app_handle: AppHandle<R>,
    state: SharedState,
    items: [MenuItem<R>; 2],
) {
    let mut last = None;
    std::thread::spawn(move || loop {
        let (alerts, coach, menu) = {
            if state.quitting() {
                return;
            }
            let Ok(mut app) = state.lock_app() else {
                return;
            };
            app.poll_reload();
            let key = (app.data_generation(), app.settings.currency.clone());
            let menu =
                (last.as_ref() != Some(&key)).then(|| menu_usage(&snapshot::tray_snapshot(&app)));
            last = Some(key);
            (app.take_background_alerts(), app.take_coach_alert(), menu)
        };

        // Menu updates run on the UI thread, outside the shared app lock.
        if let Some(lines) = menu {
            for (item, line) in items.iter().zip(lines) {
                let _ = item.set_text(line);
            }
        }
        for alert in alerts {
            send_background_alert(&app_handle, alert);
        }
        if let Some(signal) = coach {
            notifications::send_coach_alert(&app_handle, signal);
        }
        std::thread::sleep(Duration::from_secs(3));
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = color_eyre::install();
    let shared_state = Arc::new(DesktopState::default());
    let monitor_state = shared_state.clone();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            restore_main_window(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            app.set_theme(Some(Theme::Dark));
            #[cfg(any(windows, target_os = "linux"))]
            {
                app.handle()
                    .plugin(tauri_plugin_updater::Builder::new().build())?;
                app.manage(updates::PendingDesktopUpdate::default());
            }
            setup_desktop_runtime(app, monitor_state.clone())?;
            Ok(())
        })
        .menu(desktop_menu)
        .manage(shared_state)
        .on_window_event(|window, event| {
            if window.label() == TRAY_POPOVER_LABEL {
                match event {
                    WindowEvent::CloseRequested { api, .. } => {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                    WindowEvent::Focused(false) => {
                        let _ = window.hide();
                    }
                    _ => {}
                }
                return;
            }
            if window.label() != MAIN_WINDOW_LABEL {
                return;
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                let app_handle = window.app_handle();
                if !is_quitting(app_handle) {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_snapshot,
            commands::poll_state,
            commands::get_dashboard,
            commands::get_tray_snapshot,
            commands::open_main_window,
            commands::toggle_quick_view,
            commands::hide_tray_popover,
            commands::set_period,
            commands::set_tool,
            commands::set_sort,
            commands::set_project,
            commands::set_currency,
            commands::set_plan_price,
            commands::get_model_catalog,
            commands::get_tool_page,
            commands::get_project_index,
            commands::get_session_index,
            commands::get_project_page,
            commands::get_model_page,
            commands::get_analytics,
            commands::get_flow,
            commands::get_runway,
            commands::send_test_notification,
            commands::set_alert_enabled,
            commands::set_show_all_tools,
            commands::get_day_replay,
            commands::get_comparison,
            commands::get_graph,
            commands::get_coach,
            commands::get_coach_timeline,
            commands::set_coach_prompt_ignored,
            commands::clear_coach_ignored_prompts,
            commands::get_session_detail,
            commands::set_open_at_login,
            commands::set_show_dock_or_taskbar_icon,
            commands::set_mcp_http_enabled,
            commands::set_mcp_http_port,
            commands::reveal_mcp_token,
            commands::toggle_data_source,
            commands::refresh_archive,
            commands::clear_data,
            commands::refresh_currency_rates,
            commands::refresh_pricing_snapshot,
            commands::sync_claude_limits,
            commands::install_claude_statusline,
            commands::install_claude_statusline_manual,
            commands::uninstall_claude_statusline,
            commands::sync_copilot_limits,
            commands::sync_claude_subscription_limits,
            commands::sync_codex_subscription_limits,
            commands::set_claude_session_cookie,
            commands::clear_claude_session_cookie,
            commands::set_codex_session_cookie,
            commands::clear_codex_session_cookie,
            commands::get_doctor,
            commands::get_transcript_index,
            commands::search_transcripts,
            commands::set_report_dir,
            commands::report_projects,
            commands::report_preview,
            commands::generate_report,
            updates::check_desktop_update,
            updates::install_desktop_update,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tokenuse desktop application")
        .run(handle_run_event);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::{
        parse_period, parse_report_format, parse_tool, period_id, report_format_id, tool_id,
    };
    use crate::snapshot::{snapshot, tray_snapshot};
    use tokenuse::{
        app::{Period, ProjectFilter, SortMode, Tool},
        reports::ReportFormat,
    };

    #[test]
    fn report_format_helpers_roundtrip_every_format() {
        for format in ReportFormat::ALL {
            assert_eq!(
                parse_report_format(report_format_id(format)).unwrap(),
                format
            );
        }
        assert!(matches!(
            parse_report_format("html").unwrap(),
            ReportFormat::Html
        ));
        assert_eq!(report_format_id(ReportFormat::Html), "html");
        assert!(matches!(
            parse_report_format("pdf").unwrap(),
            ReportFormat::Pdf
        ));
        assert_eq!(report_format_id(ReportFormat::Pdf), "pdf");
        assert!(matches!(
            parse_report_format("xlsx").unwrap(),
            ReportFormat::Xlsx
        ));
        assert_eq!(report_format_id(ReportFormat::Xlsx), "xlsx");
    }

    #[test]
    fn period_helpers_roundtrip_every_period() {
        for period in Period::ALL {
            assert_eq!(parse_period(period_id(period)).unwrap(), period);
        }
        assert_eq!(period_id(Period::Today), "today");
        assert_eq!(period_id(Period::Last24Hours), "last-24-hours");
    }

    #[test]
    fn tool_helpers_roundtrip_antigravity_and_muse_code() {
        assert!(matches!(parse_tool("gemini").unwrap(), Tool::Gemini));
        assert_eq!(tool_id(Tool::Gemini), "gemini");
        assert_eq!(parse_tool("muse-code").unwrap(), Tool::MuseCode);
        assert_eq!(tool_id(Tool::MuseCode), "muse-code");
    }

    #[test]
    fn desktop_snapshot_includes_copy_and_config_row_ids() {
        let app = App::default();
        let snapshot = snapshot(&app);

        assert_eq!(snapshot.copy.brand.name, copy::copy().brand.name);
        assert_eq!(snapshot.config_rows[0].id, "currency_override");
        assert_eq!(snapshot.config_rows[1].id, "rates_json");

        assert!(!snapshot.mcp_http.enabled);
        assert!(!snapshot.mcp_http.running);
        assert_eq!(snapshot.mcp_http.port, snapshot.mcp_http.port.max(1));
        assert_eq!(
            snapshot.mcp_http.endpoint,
            format!("http://127.0.0.1:{}/mcp", snapshot.mcp_http.port)
        );
        assert_eq!(snapshot.mcp_http.last_error, None);
    }

    #[test]
    fn tray_snapshot_uses_today_without_changing_main_state() {
        let mut app = App::default();
        app.period = Period::AllTime;
        app.tool = Tool::ClaudeCode;
        app.sort = SortMode::Tokens;
        app.project_filter = ProjectFilter::Selected {
            identity: "project-id".into(),
            label: "Project".into(),
        };

        let period = app.period;
        let tool = app.tool;
        let sort = app.sort;
        let project_filter = app.project_filter.clone();
        let expected = app.dashboard_for(
            Period::Today,
            Tool::All,
            &ProjectFilter::All,
            &tokenuse::app::ModelFilter::All,
            SortMode::Spend,
        );
        let snapshot = tray_snapshot(&app);

        let lines = menu_usage(&snapshot);
        assert!(lines[0].contains(&snapshot.copy.periods.today));
        assert!(lines[0].contains(expected.summary.cost));
        assert!(lines[0].contains(&snapshot.copy.status.sample_data));
        assert!(lines[1].contains(expected.summary.cache_hit));
        assert_eq!(snapshot.dashboard.summary.cost, expected.summary.cost);
        assert_eq!(snapshot.dashboard.summary.calls, expected.summary.calls);
        assert_eq!(app.period, period);
        assert_eq!(app.tool, tool);
        assert_eq!(app.sort, sort);
        assert_eq!(app.project_filter, project_filter);
    }
}

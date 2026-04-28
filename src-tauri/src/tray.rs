//! 系统托盘菜单 + 主窗口显示/隐藏。

use crate::bluetooth::list_all_paired;
use crate::bt_classic;
use tauri::{
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager,
};

const ID_SHOW: &str = "show";
const ID_QUIT: &str = "quit";
const ID_REFRESH: &str = "refresh";

pub fn build(app: &AppHandle) -> tauri::Result<()> {
    let icon = default_icon();
    let menu = build_menu(app, &[])?;

    let _tray = TrayIconBuilder::with_id("main-tray")
        .icon(icon)
        .icon_as_template(false)
        .tooltip("BT Quick Connect")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(handle_menu_event)
        .on_tray_icon_event(handle_tray_event)
        .build(app)?;

    // 启动时异步刷新一次菜单
    let app_clone = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = refresh_tray_menu(&app_clone).await {
            log::warn!("刷新托盘失败: {e}");
        }
    });

    Ok(())
}

pub async fn refresh_tray_menu(app: &AppHandle) -> tauri::Result<()> {
    let devices = list_all_paired().await.unwrap_or_default();
    let menu = build_menu(app, &devices)?;
    if let Some(tray) = app.tray_by_id("main-tray") {
        tray.set_menu(Some(menu))?;
    }
    Ok(())
}

fn build_menu(
    app: &AppHandle,
    devices: &[crate::bluetooth::BtDevice],
) -> tauri::Result<Menu<tauri::Wry>> {
    let menu = Menu::new(app)?;

    if devices.is_empty() {
        menu.append(&MenuItem::with_id(
            app,
            "no-devices",
            "未发现已配对设备",
            false,
            None::<&str>,
        )?)?;
    } else {
        for d in devices {
            let label = format!(
                "{}  {}",
                if d.status == "connected" { "●" } else { "○" },
                d.name
            );
            // 子菜单：连接 / 断开 / 锁 A2DP
            let sub = Submenu::new(app, label, true)?;
            sub.append(&MenuItem::with_id(
                app,
                format!("connect|{}", d.address),
                "连接（强制 A2DP）",
                d.status != "connected",
                None::<&str>,
            )?)?;
            sub.append(&MenuItem::with_id(
                app,
                format!("disconnect|{}", d.address),
                "断开",
                d.status == "connected",
                None::<&str>,
            )?)?;
            sub.append(&MenuItem::with_id(
                app,
                format!("lock|{}", d.address),
                "锁定 A2DP（禁用 HFP）",
                true,
                None::<&str>,
            )?)?;
            menu.append(&sub)?;
        }
    }

    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(
        app, ID_REFRESH, "刷新", true, None::<&str>,
    )?)?;
    menu.append(&MenuItem::with_id(
        app, ID_SHOW, "打开主面板", true, None::<&str>,
    )?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(app, ID_QUIT, "退出", true, None::<&str>)?)?;

    Ok(menu)
}

fn handle_menu_event(app: &AppHandle, event: tauri::menu::MenuEvent) {
    let id = event.id().as_ref().to_string();
    match id.as_str() {
        ID_SHOW => show_main(app),
        ID_QUIT => app.exit(0),
        ID_REFRESH => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                let _ = refresh_tray_menu(&app).await;
            });
        }
        other => {
            // 形如 "connect|AABBCCDDEEFF"
            if let Some((action, addr)) = other.split_once('|') {
                let addr_str = addr.to_string();
                let app = app.clone();
                let action = action.to_string();
                tauri::async_runtime::spawn(async move {
                    let result = tokio::task::spawn_blocking(move || {
                        let n = bt_classic::parse_addr(&addr_str)?;
                        match action.as_str() {
                            "connect" => bt_classic::connect(n, true),
                            "disconnect" => bt_classic::disconnect(n),
                            "lock" => bt_classic::lock_a2dp(n),
                            _ => Ok(()),
                        }
                    })
                    .await;
                    if let Err(e) = result {
                        log::warn!("托盘操作失败: {e}");
                    }
                    let _ = refresh_tray_menu(&app).await;
                });
            }
        }
    }
}

fn handle_tray_event(tray: &tauri::tray::TrayIcon, event: TrayIconEvent) {
    if let TrayIconEvent::Click {
        button: MouseButton::Left,
        button_state: MouseButtonState::Up,
        ..
    } = event
    {
        show_main(tray.app_handle());
    }
}

fn show_main(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.set_focus();
        let _ = win.unminimize();
    }
}

/// 内嵌 1x1 透明 PNG（保证无图标资源时也能编译运行）。
/// 真实托盘图标请通过 `pnpm tauri icon` 或 `scripts/gen-icons.ps1` 生成后，
/// 再把下面的逻辑切换为 `include_bytes!("../icons/32x32.png")`。
fn default_icon() -> Image<'static> {
    const PNG_1X1: &[u8] = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00,
        0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49,
        0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];

    // 优先用 manifest 目录下的真实图标；缺失则用上面的 1x1 透明 PNG。
    let icon_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("icons")
        .join("32x32.png");
    if let Ok(bytes) = std::fs::read(&icon_path) {
        if let Ok(img) = Image::from_bytes(&bytes).map(|i| i.to_owned()) {
            return img;
        }
    }
    Image::from_bytes(PNG_1X1)
        .expect("embedded fallback png must be valid")
        .to_owned()
}

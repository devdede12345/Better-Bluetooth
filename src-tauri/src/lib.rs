//! Tauri 应用主入口（lib 形式以便测试）。

mod bluetooth;
mod bt_classic;
mod error;
mod proximity;
mod tray;

use bluetooth::{BtDevice, RadioStateDto};
use error::AppResult;
use tauri::{Emitter, Manager};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

#[tauri::command]
async fn list_devices() -> AppResult<Vec<BtDevice>> {
    bluetooth::list_all_paired().await
}

#[tauri::command]
async fn get_radio_state() -> AppResult<RadioStateDto> {
    bluetooth::radio_state().await
}

#[tauri::command]
async fn connect_device(address: String, force_a2dp: bool) -> AppResult<()> {
    let n = bt_classic::parse_addr(&address)?;
    tokio::task::spawn_blocking(move || bt_classic::connect(n, force_a2dp))
        .await
        .map_err(|e| error::AppError::Other(format!("join: {e}")))?
}

#[tauri::command]
async fn disconnect_device(address: String) -> AppResult<()> {
    let n = bt_classic::parse_addr(&address)?;
    tokio::task::spawn_blocking(move || bt_classic::disconnect(n))
        .await
        .map_err(|e| error::AppError::Other(format!("join: {e}")))?
}

#[tauri::command]
async fn lock_a2dp(address: String) -> AppResult<()> {
    let n = bt_classic::parse_addr(&address)?;
    tokio::task::spawn_blocking(move || bt_classic::lock_a2dp(n))
        .await
        .map_err(|e| error::AppError::Other(format!("join: {e}")))?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = env_logger::try_init();

    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .invoke_handler(tauri::generate_handler![
            list_devices,
            get_radio_state,
            connect_device,
            disconnect_device,
            lock_a2dp,
        ])
        .setup(|app| {
            let handle = app.handle().clone();

            // 系统托盘
            tray::build(&handle)?;

            // 弹窗窗口默认隐藏，按需 show()
            if let Some(popup) = app.get_webview_window("popup") {
                let _ = popup.hide();
            }

            // 启动 BLE 邻近监听
            if let Err(e) = proximity::start(handle.clone()) {
                log::warn!("启动邻近监听失败: {e}");
            }

            // 全局快捷键：Ctrl+Alt+B 切换主面板；Ctrl+Alt+L 锁 A2DP（首个已连接设备）
            let toggle = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyB);
            let lock = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyL);
            let h2 = handle.clone();
            handle
                .global_shortcut()
                .on_shortcut(toggle, move |_app, _sc, ev| {
                    if matches!(ev.state(), ShortcutState::Pressed) {
                        if let Some(win) = h2.get_webview_window("main") {
                            let visible = win.is_visible().unwrap_or(false);
                            if visible {
                                let _ = win.hide();
                            } else {
                                let _ = win.show();
                                let _ = win.set_focus();
                            }
                        }
                    }
                })
                .ok();

            let h3 = handle.clone();
            handle
                .global_shortcut()
                .on_shortcut(lock, move |_app, _sc, ev| {
                    if matches!(ev.state(), ShortcutState::Pressed) {
                        let h = h3.clone();
                        tauri::async_runtime::spawn(async move {
                            if let Ok(devs) = bluetooth::list_all_paired().await {
                                if let Some(d) = devs.into_iter().find(|d| d.status == "connected") {
                                    if let Ok(addr) = bt_classic::parse_addr(&d.address) {
                                        let _ = tokio::task::spawn_blocking(move || {
                                            bt_classic::lock_a2dp(addr)
                                        })
                                        .await;
                                        let _ = h.emit(
                                            "toast",
                                            format!("已锁定 A2DP: {}", d.name),
                                        );
                                    }
                                }
                            }
                        });
                    }
                })
                .ok();

            Ok(())
        })
        .on_window_event(|window, event| {
            // 关闭主窗口 → 隐藏到托盘
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    let _ = window.hide();
                    api.prevent_close();
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

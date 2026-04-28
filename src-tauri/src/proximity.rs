//! BLE 广播监听 → 磁吸弹窗触发。
//!
//! MVP 实现：监听 BLE Advertisement，对 RSSI 高于阈值且地址属于已配对集合
//! 的设备触发一次 popup 事件（带冷却）。
//!
//! 未来可拓展：识别 Apple 厂商数据 (0x004C) 中的 AirPods Continuity 协议。

use crate::bluetooth::list_all_paired;
use crate::error::AppResult;
use parking_lot::Mutex;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use windows::Devices::Bluetooth::Advertisement::{
    BluetoothLEAdvertisementReceivedEventArgs, BluetoothLEAdvertisementWatcher,
    BluetoothLEScanningMode,
};
use windows::Foundation::TypedEventHandler;

#[derive(Clone, Serialize)]
pub struct PopupPayload {
    pub address: String,
    pub name: String,
    pub rssi: Option<i16>,
}

const RSSI_TRIGGER: i16 = -55;
const COOLDOWN_SECS: u64 = 60;

pub fn start(app: AppHandle) -> AppResult<()> {
    let last_shown: Arc<Mutex<HashMap<u64, Instant>>> = Arc::new(Mutex::new(HashMap::new()));

    // 拉取一次已配对设备地址 → 名字的映射
    let app_clone = app.clone();
    tauri::async_runtime::spawn(async move {
        let known = match list_all_paired().await {
            Ok(list) => list
                .into_iter()
                .map(|d| {
                    let n = u64::from_str_radix(&d.address, 16).unwrap_or(0);
                    (n, d.name)
                })
                .collect::<HashMap<u64, String>>(),
            Err(_) => HashMap::new(),
        };

        if let Err(e) = run_watcher(app_clone, known, last_shown) {
            log::warn!("proximity watcher 启动失败: {e}");
        }
    });

    Ok(())
}

fn run_watcher(
    app: AppHandle,
    known: HashMap<u64, String>,
    last_shown: Arc<Mutex<HashMap<u64, Instant>>>,
) -> AppResult<()> {
    let watcher = BluetoothLEAdvertisementWatcher::new()?;
    watcher.SetScanningMode(BluetoothLEScanningMode::Active)?;

    let known = Arc::new(known);

    let handler = TypedEventHandler::<
        BluetoothLEAdvertisementWatcher,
        BluetoothLEAdvertisementReceivedEventArgs,
    >::new(move |_sender, args| {
        let Some(args) = args.as_ref() else {
            return Ok(());
        };
        let addr = args.BluetoothAddress().unwrap_or(0);
        let rssi = args.RawSignalStrengthInDBm().unwrap_or(-127);

        if rssi < RSSI_TRIGGER {
            return Ok(());
        }
        let Some(name) = known.get(&addr) else {
            return Ok(());
        };

        // 冷却检查
        {
            let mut map = last_shown.lock();
            if let Some(t) = map.get(&addr) {
                if t.elapsed() < Duration::from_secs(COOLDOWN_SECS) {
                    return Ok(());
                }
            }
            map.insert(addr, Instant::now());
        }

        let payload = PopupPayload {
            address: format!("{:012X}", addr & 0x0000_FFFF_FFFF_FFFF),
            name: name.clone(),
            rssi: Some(rssi),
        };
        let _ = app.emit("popup-show", payload);
        if let Some(win) = app.get_webview_window("popup") {
            let _ = win.show();
        }
        Ok(())
    });

    watcher.Received(&handler)?;
    watcher.Start()?;

    // 让 watcher 长生命周期：泄漏到全局
    std::mem::forget(watcher);
    Ok(())
}


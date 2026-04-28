//! WinRT 蓝牙枚举与状态查询。
//!
//! 使用 Windows.Devices.Bluetooth + Windows.Devices.Enumeration 列出
//! 已配对设备，并报告其连接状态与设备类别。
//!
//! 注意：实际的 connect / disconnect 通过 Win32 BluetoothSetServiceState
//! 实现（见 `bt_classic`），因为 WinRT 不直接暴露 Classic BT 的连接控制。

use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use windows::core::HSTRING;
use windows::Devices::Bluetooth::{BluetoothConnectionStatus, BluetoothDevice, BluetoothLEDevice};
use windows::Devices::Enumeration::DeviceInformation;
use windows::Devices::Radios::{Radio, RadioKind, RadioState};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BtDevice {
    pub id: String,
    /// 12-hex 大写，例如 "AABBCCDDEEFF"
    pub address: String,
    pub name: String,
    pub status: &'static str, // "connected" | "disconnected" | "unknown"
    pub is_classic: bool,
    pub paired: bool,
    pub kind: &'static str, // headphones | speaker | phone | keyboard | mouse | generic
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RadioStateDto {
    pub available: bool,
    pub on: bool,
}

/// 列出所有已配对 Classic BT 设备。
pub async fn list_paired_classic() -> AppResult<Vec<BtDevice>> {
    tokio::task::spawn_blocking(|| -> AppResult<Vec<BtDevice>> {
        let selector = BluetoothDevice::GetDeviceSelectorFromPairingState(true)?;
        let infos = DeviceInformation::FindAllAsyncAqsFilter(&selector)?.get()?;
        let mut out = Vec::with_capacity(infos.Size()? as usize);
        for di in &infos {
            let id = di.Id()?.to_string_lossy();
            // FromIdAsync 可能返回 null（设备临时下线）
            match BluetoothDevice::FromIdAsync(&HSTRING::from(&id))?.get() {
                Ok(dev) => {
                    let addr = format_addr(dev.BluetoothAddress().unwrap_or(0));
                    let name = dev
                        .Name()
                        .map(|n| n.to_string_lossy())
                        .unwrap_or_else(|_| "(未命名)".into());
                    let status = match dev.ConnectionStatus().unwrap_or(BluetoothConnectionStatus(0)) {
                        BluetoothConnectionStatus(1) => "connected",
                        BluetoothConnectionStatus(0) => "disconnected",
                        _ => "unknown",
                    };
                    let cod = dev.ClassOfDevice().ok();
                    let kind = cod
                        .as_ref()
                        .map(|c| classify_cod(c.RawValue().unwrap_or(0)))
                        .unwrap_or("generic");
                    out.push(BtDevice {
                        id,
                        address: addr,
                        name,
                        status,
                        is_classic: true,
                        paired: true,
                        kind,
                    });
                }
                _ => continue,
            }
        }
        Ok(out)
    })
    .await
    .map_err(|e| AppError::Other(format!("join error: {e}")))?
}

/// 列出所有已配对 BLE 设备（合并到主列表）。
pub async fn list_paired_ble() -> AppResult<Vec<BtDevice>> {
    tokio::task::spawn_blocking(|| -> AppResult<Vec<BtDevice>> {
        let selector = BluetoothLEDevice::GetDeviceSelectorFromPairingState(true)?;
        let infos = DeviceInformation::FindAllAsyncAqsFilter(&selector)?.get()?;
        let mut out = Vec::with_capacity(infos.Size()? as usize);
        for di in &infos {
            let id = di.Id()?.to_string_lossy();
            if let Ok(dev) = BluetoothLEDevice::FromIdAsync(&HSTRING::from(&id))?.get() {
                let addr = format_addr(dev.BluetoothAddress().unwrap_or(0));
                let name = dev
                    .Name()
                    .map(|n| n.to_string_lossy())
                    .unwrap_or_else(|_| "(未命名)".into());
                let status = match dev.ConnectionStatus().unwrap_or(BluetoothConnectionStatus(0)) {
                    BluetoothConnectionStatus(1) => "connected",
                    BluetoothConnectionStatus(0) => "disconnected",
                    _ => "unknown",
                };
                out.push(BtDevice {
                    id,
                    address: addr,
                    name,
                    status,
                    is_classic: false,
                    paired: true,
                    kind: "generic",
                });
            }
        }
        Ok(out)
    })
    .await
    .map_err(|e| AppError::Other(format!("join error: {e}")))?
}

/// 合并 Classic + BLE，按地址去重。
pub async fn list_all_paired() -> AppResult<Vec<BtDevice>> {
    let mut classic = list_paired_classic().await.unwrap_or_default();
    let ble = list_paired_ble().await.unwrap_or_default();
    let known: std::collections::HashSet<String> =
        classic.iter().map(|d| d.address.clone()).collect();
    for d in ble {
        if !known.contains(&d.address) {
            classic.push(d);
        }
    }
    Ok(classic)
}

/// 查询第一个蓝牙 Radio 的开关状态。
pub async fn radio_state() -> AppResult<RadioStateDto> {
    tokio::task::spawn_blocking(|| -> AppResult<RadioStateDto> {
        let radios = Radio::GetRadiosAsync()?.get()?;
        for r in &radios {
            if r.Kind()? == RadioKind::Bluetooth {
                let on = matches!(r.State()?, RadioState::On);
                return Ok(RadioStateDto {
                    available: true,
                    on,
                });
            }
        }
        Ok(RadioStateDto {
            available: false,
            on: false,
        })
    })
    .await
    .map_err(|e| AppError::Other(format!("join error: {e}")))?
}

fn format_addr(addr: u64) -> String {
    format!("{:012X}", addr & 0x0000_FFFF_FFFF_FFFF)
}

/// 用 Class-of-Device 主类粗略判定图标类型。
/// CoD 主类位段 8..12 = Major Device Class
/// 0x04 = Audio/Video, 0x05 = Peripheral, 0x02 = Phone, ...
fn classify_cod(cod: u32) -> &'static str {
    let major = (cod >> 8) & 0x1F;
    let minor = (cod >> 2) & 0x3F;
    match major {
        0x04 => match minor {
            0x01 | 0x02 | 0x06 => "headphones", // Wearable Headset / Hands-free / Headphones
            0x05 | 0x14 => "speaker",
            _ => "headphones",
        },
        0x02 => "phone",
        0x05 => match minor {
            0x10 => "keyboard",
            0x20 => "mouse",
            _ => "generic",
        },
        _ => "generic",
    }
}

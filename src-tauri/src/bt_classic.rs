//! Win32 BluetoothAPIs.h 封装：枚举 Radio / 设备 + 控制 service state。
//!
//! 通过对 service GUID 设置 ENABLE/DISABLE 来实现 Classic BT 的连接/断开。
//! 这也是实现“强制 A2DP / 禁用 HFP”的唯一可靠方法。
//!
//! 关键 SDP service GUIDs（蓝牙 SIG 标准）：
//! - A2DP Sink (高音质双声道):       0x110B
//! - AVRCP (媒体控制):               0x110E
//! - HFP Hands-Free (单声道通话):    0x111E
//! - HSP Headset:                   0x1108

use crate::error::{AppError, AppResult};
use windows::core::GUID;
use windows::Win32::Devices::Bluetooth::{
    BluetoothFindDeviceClose, BluetoothFindFirstDevice, BluetoothFindFirstRadio,
    BluetoothFindNextDevice, BluetoothFindNextRadio, BluetoothFindRadioClose,
    BluetoothSetServiceState, BLUETOOTH_DEVICE_INFO, BLUETOOTH_DEVICE_SEARCH_PARAMS,
    BLUETOOTH_FIND_RADIO_PARAMS, BLUETOOTH_SERVICE_DISABLE, BLUETOOTH_SERVICE_ENABLE,
};
use windows::Win32::Foundation::{CloseHandle, HANDLE};

/// A2DP Sink (Advanced Audio Distribution Profile).
pub const SVC_A2DP_SINK: GUID = GUID::from_u128(0x0000110B_0000_1000_8000_00805F9B34FB);
/// AVRCP Remote Control.
pub const SVC_AVRCP: GUID = GUID::from_u128(0x0000110E_0000_1000_8000_00805F9B34FB);
/// Hands-Free Profile (HFP) — 通话时被自动启用，导致音质下降。
pub const SVC_HFP: GUID = GUID::from_u128(0x0000111E_0000_1000_8000_00805F9B34FB);
/// Headset Profile (legacy HSP).
pub const SVC_HSP: GUID = GUID::from_u128(0x00001108_0000_1000_8000_00805F9B34FB);

/// 解析 12-hex 大写字符串到 u64 (仅低 48 位有效)。
pub fn parse_addr(s: &str) -> AppResult<u64> {
    let s = s.trim().replace([':', '-', ' '], "");
    if s.len() != 12 {
        return Err(AppError::Other(format!("地址格式无效: {s}")));
    }
    u64::from_str_radix(&s, 16).map_err(|_| AppError::Other(format!("地址解析失败: {s}")))
}

/// 对每个 radio 查找 device_info（按地址匹配），返回首个命中的 (radio_handle, device_info)。
/// 调用方负责调用 `CloseHandle(radio)`。
fn find_device(target_addr: u64) -> AppResult<(HANDLE, BLUETOOTH_DEVICE_INFO)> {
    unsafe {
        let radio_params = BLUETOOTH_FIND_RADIO_PARAMS {
            dwSize: std::mem::size_of::<BLUETOOTH_FIND_RADIO_PARAMS>() as u32,
        };
        let mut radio_handle = HANDLE::default();
        let radio_find = BluetoothFindFirstRadio(&radio_params, &mut radio_handle)
            .map_err(|e| AppError::Other(format!("BluetoothFindFirstRadio 失败: {e}")))?;
        if radio_find.is_invalid() {
            return Err(AppError::Other("未找到蓝牙 Radio".into()));
        }

        loop {
            // 在该 radio 下枚举设备
            let search = BLUETOOTH_DEVICE_SEARCH_PARAMS {
                dwSize: std::mem::size_of::<BLUETOOTH_DEVICE_SEARCH_PARAMS>() as u32,
                fReturnAuthenticated: true.into(),
                fReturnRemembered: true.into(),
                fReturnUnknown: false.into(),
                fReturnConnected: true.into(),
                fIssueInquiry: false.into(),
                cTimeoutMultiplier: 0,
                hRadio: radio_handle,
            };
            let mut info = BLUETOOTH_DEVICE_INFO {
                dwSize: std::mem::size_of::<BLUETOOTH_DEVICE_INFO>() as u32,
                ..Default::default()
            };

            if let Ok(dev_find) = BluetoothFindFirstDevice(&search, &mut info) {
                if !dev_find.is_invalid() {
                    loop {
                        if info.Address.Anonymous.ullLong == target_addr {
                            let _ = BluetoothFindDeviceClose(dev_find);
                            let _ = BluetoothFindRadioClose(radio_find);
                            return Ok((radio_handle, info));
                        }
                        // 重置 dwSize 后调 next
                        info.dwSize = std::mem::size_of::<BLUETOOTH_DEVICE_INFO>() as u32;
                        if BluetoothFindNextDevice(dev_find, &mut info).is_err() {
                            break;
                        }
                    }
                    let _ = BluetoothFindDeviceClose(dev_find);
                }
            }

            // 切到下一个 radio
            let _ = CloseHandle(radio_handle);
            radio_handle = HANDLE::default();
            if BluetoothFindNextRadio(radio_find, &mut radio_handle).is_err() {
                break;
            }
        }

        let _ = BluetoothFindRadioClose(radio_find);
        Err(AppError::DeviceNotFound(format!("{:012X}", target_addr)))
    }
}

/// 启用某 service GUID（实质上发起连接）。
fn set_service(addr: u64, service: &GUID, enable: bool) -> AppResult<()> {
    let (radio, info) = find_device(addr)?;
    let flags = if enable {
        BLUETOOTH_SERVICE_ENABLE
    } else {
        BLUETOOTH_SERVICE_DISABLE
    };
    let result = unsafe { BluetoothSetServiceState(radio, &info, service, flags) };
    unsafe {
        let _ = CloseHandle(radio);
    }
    if result == 0 {
        Ok(())
    } else {
        Err(AppError::Other(format!(
            "BluetoothSetServiceState 失败: 0x{:08X}",
            result
        )))
    }
}

/// 连接设备：启用 A2DP + AVRCP；当 `force_a2dp=true` 时同时禁用 HFP/HSP。
pub fn connect(addr: u64, force_a2dp: bool) -> AppResult<()> {
    // 优先尝试音频相关 profile；忽略单个失败（不一定所有设备支持每一项）
    let _ = set_service(addr, &SVC_A2DP_SINK, true);
    let _ = set_service(addr, &SVC_AVRCP, true);
    if force_a2dp {
        let _ = set_service(addr, &SVC_HFP, false);
        let _ = set_service(addr, &SVC_HSP, false);
    } else {
        let _ = set_service(addr, &SVC_HFP, true);
    }
    Ok(())
}

/// 断开设备：把已知音频 profile 全部 disable。
pub fn disconnect(addr: u64) -> AppResult<()> {
    let _ = set_service(addr, &SVC_A2DP_SINK, false);
    let _ = set_service(addr, &SVC_AVRCP, false);
    let _ = set_service(addr, &SVC_HFP, false);
    let _ = set_service(addr, &SVC_HSP, false);
    Ok(())
}

/// 仅强锁 A2DP（保留 A2DP，禁用 HFP/HSP）。
pub fn lock_a2dp(addr: u64) -> AppResult<()> {
    set_service(addr, &SVC_HFP, false)?;
    let _ = set_service(addr, &SVC_HSP, false);
    Ok(())
}

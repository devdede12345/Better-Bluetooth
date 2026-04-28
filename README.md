# BT Quick Connect — Windows 蓝牙快捷连接助手

> 像 macOS / Android 一样的常驻托盘蓝牙菜单 + AirPods 风格磁吸弹窗 + 强制 A2DP 高音质锁。  
> 基于 **Tauri 2 + Rust + 原生 WinRT/Win32 API**。

## 特性（MVP 已实现）

- ✅ **托盘快捷菜单**：左键单击托盘图标弹出已配对设备列表，子菜单中点击即连接 / 断开。
- ✅ **主面板 UI**：现代深色 / 浅色自适应主题，搜索过滤，连接状态徽章。
- ✅ **强制 A2DP 锁**：通过 `BluetoothSetServiceState` 禁用 HFP（`0x111E`）/ HSP（`0x1108`），保留 A2DP（`0x110B`）+ AVRCP（`0x110E`），解决 Windows 把耳机切成 Hands-Free 导致音质极差的问题。
- ✅ **全局快捷键**：
  - `Ctrl+Alt+B`：显示/隐藏主面板
  - `Ctrl+Alt+L`：把当前已连接的耳机锁定到 A2DP
- ✅ **磁吸式弹窗（实验）**：监听 BLE 广播，已配对设备靠近且 RSSI ≥ −55 dBm 时弹出连接卡片（60 秒内不重复弹）。
- ✅ **蓝牙 Radio 状态指示**：标题栏小圆点。

## 目录结构

```
.
├── index.html                 # 主面板入口
├── popup.html                 # 磁吸弹窗入口
├── src/                       # 前端 TS + CSS
│   ├── main.ts
│   ├── popup.ts
│   ├── styles.css
│   ├── popup.css
│   └── types.ts
├── src-tauri/
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   ├── build.rs
│   ├── capabilities/default.json
│   ├── icons/                 # 由 scripts/gen-icons.ps1 生成
│   └── src/
│       ├── main.rs
│       ├── lib.rs             # Tauri 应用主入口、命令、快捷键
│       ├── error.rs
│       ├── bluetooth.rs       # WinRT 枚举 / 状态查询
│       ├── bt_classic.rs      # Win32 BluetoothSetServiceState 连接/断开/锁 A2DP
│       ├── proximity.rs       # BLE Advertisement 邻近监听
│       └── tray.rs            # 托盘菜单
├── scripts/gen-icons.ps1
├── package.json
├── vite.config.ts
└── tsconfig.json
```

## 一次性环境准备

### 1. 安装 Rust 工具链

```powershell
winget install Rustlang.Rustup
# 重开终端后
rustup default stable
```

### 2. 安装 Visual Studio Build Tools (含 C++ workload)

```powershell
winget install Microsoft.VisualStudio.2022.BuildTools --override "--passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

### 3. WebView2 Runtime（Win11 已自带，Win10 用户需手动）

```powershell
winget install Microsoft.EdgeWebView2Runtime
```

### 4. 安装 Node 依赖 + 生成图标

```powershell
pnpm install
pwsh scripts/gen-icons.ps1
# 或者用更专业的方式（推荐）：
# pnpm tauri icon path\to\your-source.png
```

## 开发模式

```powershell
pnpm tauri dev
```

启动后：

- 主窗口默认隐藏；左键点托盘图标 / 按 `Ctrl+Alt+B` 显示。
- 右键托盘图标查看菜单。

## 打包

```powershell
pnpm tauri build
# 产物：src-tauri/target/release/bundle/{msi,nsis}/...
```

## 实现说明 / 关键点

### 为什么用 Win32 而不是 WinRT 控制连接？

Windows.Devices.Bluetooth (WinRT) 只暴露**枚举 + 状态读取**，**没有**直接的 `Connect()` / `Disconnect()` 接口给 Classic BR/EDR。
真正能在 Windows 上以编程方式控制 Classic 蓝牙耳机连接的只有 Win32 `BluetoothAPIs.h` 中的 **`BluetoothSetServiceState`**：通过对每个 SDP service GUID 设置 `ENABLE` / `DISABLE` 来"连接 / 断开"该 profile。

| Profile | GUID | 用途 |
|---|---|---|
| A2DP Sink | `0000110B-…` | 高音质双声道 |
| AVRCP | `0000110E-…` | 媒体控制 |
| HFP | `0000111E-…` | 通话（单声道、低带宽，**音质杀手**） |
| HSP | `00001108-…` | Headset (legacy) |

**强制 A2DP** = 在连接时只 enable A2DP+AVRCP，并 **disable HFP/HSP**。这等同于"麦克风不可用，但音乐不会再被切到通话模式"。需要使用麦克风时关闭此选项即可。

### 邻近弹窗

通过 `BluetoothLEAdvertisementWatcher` 监听 BLE 广播，按 RSSI 阈值触发。后续可解析 Apple Continuity 协议（厂商 ID `0x004C`）实现 AirPods 专属电量/弹窗效果，那需要逆向具体格式，本仓库目前为通用实现。

### 已知限制

- 大多数耳机走 BR/EDR Classic，BLE Watcher 不一定能捕获其广播；要真正像 AirPods 一样的"靠近自动弹"，对于非 Apple 设备需配合厂商私有协议或开启 LE Audio。
- "多点连接"通常依赖耳机厂商 SDK / 手机 App，Windows 侧没有标准 API。本工具的"切换设备"目前指**在本机的多个已配对耳机间切换连接**。
- 修改 service state 需要管理员权限的情况：通常**不需要**管理员，但若你的蓝牙驱动栈非微软通用驱动，调用可能返回 `ERROR_NOT_SUPPORTED`。

## 路线图

- [ ] AirPods Continuity 弹窗 + 电量
- [ ] 自动检测进入会议软件并临时切回 HFP 用麦克风，会议结束后切回 A2DP
- [ ] 多 Radio 切换
- [ ] 设备自定义图标 / 别名 / 排序
- [ ] 通知中心快捷开关（替代 Windows 自带"快速操作"）

## 许可

MIT

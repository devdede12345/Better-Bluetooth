// 隐藏 Windows 控制台（仅 release）
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    bt_quick_connect_lib::run();
}

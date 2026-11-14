// 图标换过之后要让本脚本重跑，否则 Windows 资源里还是旧 ico（2026-11-14 强制重跑图标资源）
fn main() {
    tauri_build::build()
}

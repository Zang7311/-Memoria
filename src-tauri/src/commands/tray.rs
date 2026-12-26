// 《铃·记忆体》IPC：悬浮球可见性控制（AI-6 任务 10 / 任务 2）
// 悬浮球窗口由 setup 创建（label = "floating-ball"），此命令控制显示/隐藏
use crate::error::AppError;
use crate::types::SetFloatingBallVisibilityRequest;
use tauri::AppHandle;

/// 显示/隐藏悬浮球
#[tauri::command]
pub fn set_floating_ball_visibility(
    app: AppHandle,
    request: SetFloatingBallVisibilityRequest,
) -> Result<(), AppError> {
    crate::desktop::pet_manager::set_ball_visible(&app, request.visible)
}

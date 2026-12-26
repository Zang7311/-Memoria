//! 统一管理应用内圆球与独立桌宠的显示入口。
use crate::{config::store, desktop::native_pet, error::AppError};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager};

static TRANSITION: Mutex<()> = Mutex::new(());

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PetStyle {
    Native,
    Ball,
    Off,
}

impl PetStyle {
    pub fn parse(value: &str) -> Result<Self, AppError> {
        match value {
            "native" => Ok(Self::Native),
            "ball" => Ok(Self::Ball),
            "off" => Ok(Self::Off),
            _ => Err(AppError::ConfigError("未知桌宠形态".into())),
        }
    }

    fn from_flags(native: bool, ball: bool) -> Self {
        if native {
            Self::Native
        } else if ball {
            Self::Ball
        } else {
            Self::Off
        }
    }

    fn flags(self) -> (bool, bool) {
        (self == Self::Native, self == Self::Ball)
    }
}

fn apply_windows(app: &AppHandle, style: PetStyle) -> Result<(), AppError> {
    let ball = app.get_webview_window("floating-ball");
    // 先关闭另一种形态，再打开目标形态。
    if style != PetStyle::Ball {
        if let Some(ball) = &ball {
            ball.hide().map_err(|e| AppError::InternalError(e.to_string()))?;
        }
    }
    if style != PetStyle::Native {
        native_pet::stop();
    }
    match style {
        PetStyle::Native => {
            let status = native_pet::start(app)?;
            if !status.running {
                return Err(AppError::InternalError(status.message));
            }
        }
        PetStyle::Ball => {
            if native_pet::another_pet_running() {
                return Err(AppError::InternalError("检测到单独启动的桌宠，请先退出它再打开圆球".into()));
            }
            let ball = ball.ok_or_else(|| AppError::InternalError("圆球窗口尚未创建".into()))?;
            ball.set_always_on_top(true).map_err(|e| AppError::InternalError(e.to_string()))?;
            ball.show().map_err(|e| AppError::InternalError(e.to_string()))?;
        }
        PetStyle::Off => {}
    }
    let _ = app.emit("floating-ball-toggled", ());
    Ok(())
}

/// 启动时处理旧配置中两个开关同时开启的情况，优先保留独立桌宠。
pub fn reconcile(app: &AppHandle) -> Result<(), AppError> {
    let _guard = TRANSITION.lock().unwrap_or_else(|e| e.into_inner());
    let cfg = store::get_config();
    let style = PetStyle::from_flags(cfg.native_pet_enabled, cfg.floating_ball_enabled);
    if cfg.native_pet_enabled && cfg.floating_ball_enabled {
        store::modify_config(|cfg| {
            cfg.floating_ball_enabled = false;
            Ok(())
        })?;
    }
    match apply_windows(app, style) {
        Err(error) if style == PetStyle::Native && !native_pet::another_pet_running() => {
            log::warn!("[pet] 独立桌宠启动失败，尝试圆球：{error}");
            select_locked(app, PetStyle::Ball)
        }
        result => result,
    }
}

// 调用方持有 TRANSITION，确保读取配置和切换窗口属于同一次操作。
fn select_locked(app: &AppHandle, style: PetStyle) -> Result<(), AppError> {
    let cfg = store::get_config();
    let previous = PetStyle::from_flags(cfg.native_pet_enabled, cfg.floating_ball_enabled);
    let old_flags = (cfg.native_pet_enabled, cfg.floating_ball_enabled);
    let old_last = cfg.last_pet_style.clone();
    let (native, ball) = style.flags();
    let last = match style {
        PetStyle::Native => Some("native".to_string()),
        PetStyle::Ball => Some("ball".to_string()),
        PetStyle::Off => match previous {
            PetStyle::Native => Some("native".to_string()),
            PetStyle::Ball => Some("ball".to_string()),
            PetStyle::Off => old_last.clone(),
        },
    };
    if old_flags != (native, ball) || old_last != last {
        store::modify_config(|cfg| {
            cfg.native_pet_enabled = native;
            cfg.floating_ball_enabled = ball;
            cfg.last_pet_style = last;
            Ok(())
        })?;
    }
    if let Err(error) = apply_windows(app, style) {
        if old_flags != (native, ball) || old_last != store::get_config().last_pet_style {
            if let Err(restore_error) = store::modify_config(|cfg| {
                cfg.native_pet_enabled = old_flags.0;
                cfg.floating_ball_enabled = old_flags.1;
                cfg.last_pet_style = old_last;
                Ok(())
            }) {
                log::warn!("[pet] 恢复配置失败：{restore_error}");
            }
        }
        if let Err(restore_error) = apply_windows(app, previous) {
            log::warn!("[pet] 恢复桌宠失败：{restore_error}");
        }
        return Err(error);
    }
    Ok(())
}

pub fn select(app: &AppHandle, style: PetStyle) -> Result<(), AppError> {
    let _guard = TRANSITION.lock().unwrap_or_else(|e| e.into_inner());
    select_locked(app, style)
}

pub fn set_ball_visible(app: &AppHandle, visible: bool) -> Result<(), AppError> {
    let _guard = TRANSITION.lock().unwrap_or_else(|e| e.into_inner());
    if visible {
        return select_locked(app, PetStyle::Ball);
    }
    let cfg = store::get_config();
    if cfg.floating_ball_enabled && !cfg.native_pet_enabled {
        select_locked(app, PetStyle::Off)
    } else {
        if let Some(ball) = app.get_webview_window("floating-ball") {
            ball.hide().map_err(|e| AppError::InternalError(e.to_string()))?;
        }
        Ok(())
    }
}

fn is_visible(app: &AppHandle) -> bool {
    native_pet::status(app).running
        || app.get_webview_window("floating-ball")
            .and_then(|ball| ball.is_visible().ok()).unwrap_or(false)
}

/// 显隐按钮恢复当前或上次选择的形态。
#[tauri::command]
pub fn toggle_pet_visibility(app: AppHandle) -> Result<bool, AppError> {
    let _guard = TRANSITION.lock().unwrap_or_else(|e| e.into_inner());
    if is_visible(&app) {
        select_locked(&app, PetStyle::Off)?;
    } else {
        let cfg = store::get_config();
        let current = PetStyle::from_flags(cfg.native_pet_enabled, cfg.floating_ball_enabled);
        let style = if current != PetStyle::Off {
            current
        } else if cfg.last_pet_style.as_deref() == Some("ball") {
            PetStyle::Ball
        } else {
            PetStyle::Native
        };
        select_locked(&app, style)?;
    }
    Ok(is_visible(&app))
}

#[tauri::command]
pub fn get_pet_visibility(app: AppHandle) -> bool {
    let _guard = TRANSITION.lock().unwrap_or_else(|e| e.into_inner());
    is_visible(&app)
}

pub fn restart_native(app: &AppHandle) -> Result<(), AppError> {
    let _guard = TRANSITION.lock().unwrap_or_else(|e| e.into_inner());
    if store::get_config().native_pet_enabled {
        native_pet::stop();
        apply_windows(app, PetStyle::Native)?;
    }
    Ok(())
}

#[tauri::command]
pub fn set_pet_style(app: AppHandle, style: String) -> Result<(), AppError> {
    select(&app, PetStyle::parse(&style)?)
}

#[cfg(test)]
mod tests {
    use super::PetStyle::*;

    #[test]
    fn legacy_flags_resolve_to_one_style() {
        assert_eq!(super::PetStyle::from_flags(true, true), Native);
        assert_eq!(super::PetStyle::from_flags(false, true), Ball);
        assert_eq!(super::PetStyle::from_flags(false, false), Off);
        for style in [Native, Ball, Off] {
            let (native, ball) = style.flags();
            assert!(!(native && ball));
            assert_eq!(super::PetStyle::from_flags(native, ball), style);
        }
    }
}

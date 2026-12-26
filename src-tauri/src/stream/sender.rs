// 《铃·记忆体》流式事件推送封装
// 统一封装 chat_chunk / chat_end / chat_error 三个事件
// 注意：前端 listen<string>('chat_chunk') 只收裸字符串，故 payload 直接是片段字符串
use tauri::{AppHandle, Emitter};
use crate::error::AppError;
tokio::task_local! {
    static SILENT_CHAT_EVENTS: bool;
}

/// 独立的虚拟形象回复不应写入主聊天的流式事件。
pub async fn without_chat_events<F: std::future::Future>(future: F) -> F::Output {
    SILENT_CHAT_EVENTS.scope(true, future).await
}

fn events_suppressed() -> bool {
    SILENT_CHAT_EVENTS.try_with(|silent| *silent).unwrap_or(false)
}


/// 推送一段回复内容（每次 2~5 字）
pub fn send_chunk(app: &AppHandle, chunk: &str) -> Result<(), AppError> {
    if events_suppressed() { return Ok(()); }
    app.emit("chat_chunk", chunk)?;
    Ok(())
}

/// 推送流式结束信号
pub fn send_end(app: &AppHandle) -> Result<(), AppError> {
    if events_suppressed() { return Ok(()); }
    app.emit("chat_end", ())?;
    Ok(())
}

/// 推送流式错误（前端显示对应提示）
pub fn send_error(app: &AppHandle, error: &str) -> Result<(), AppError> {
    if events_suppressed() { return Ok(()); }
    let error = crate::config::store::get_runtime_config().redact_api_secrets(error);
    app.emit("chat_error", error)?;
    Ok(())
}

/// 推送 token 用量（API 模式流式结束前；脚本/本地模式不发此事件）
pub fn send_usage(app: &AppHandle, usage: &crate::types::Usage) -> Result<(), AppError> {
    if events_suppressed() { return Ok(()); }
    app.emit("chat_usage", usage)?;
    Ok(())
}

/// 推送本次回复的选模型情况（AI 判断 / 本地回退 / 未启用），供前端显示调用状态
pub fn send_route(app: &AppHandle, info: &crate::types::ChatRouteInfo) -> Result<(), AppError> {
    if events_suppressed() { return Ok(()); }
    app.emit("chat_route", info)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn silence_is_scoped_to_the_current_task() {
        assert!(!events_suppressed());
        without_chat_events(async {
            assert!(events_suppressed());
            assert!(!tokio::spawn(async { events_suppressed() }).await.unwrap());
        }).await;
        assert!(!events_suppressed());
    }
}

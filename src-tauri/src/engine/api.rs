// 《铃·记忆体》API 模式引擎（OpenAI 兼容 /v1/chat/completions）
// 支持流式（stream: true），逐行解析 data: 之间的 JSON，提取 delta.content。
// 若 API 不支持流式，则回退：收到完整回复后以 15ms 间隔逐字推送。
use crate::engine;
use crate::error::AppError;
use crate::stream::sender;
use crate::types::{Memory, Setting, Usage};
use futures_util::StreamExt;
use serde::Deserialize;
use tauri::AppHandle;

pub fn slot_api_credentials(
    cfg: &crate::types::AppConfig,
    slot: Option<&crate::types::ModelSlot>,
) -> Result<(String, Option<String>), AppError> {
    let base_url = slot.and_then(|slot| slot.base_url.as_deref())
        .map(str::trim).filter(|url| !url.is_empty())
        .or(cfg.api_base_url.as_deref()).unwrap_or_default().to_string();
    let slot_key = slot.map(|slot| (&slot.api_key_plain, &slot.api_key_encrypted));
    let (plain, encrypted) = slot_key.filter(|(plain, encrypted)|
        plain.as_deref().into_iter().chain(encrypted.as_deref()).any(|key| !key.is_empty())
    ).unwrap_or((&cfg.api_key_plain, &cfg.api_key_encrypted));
    let key = if let Some(encrypted) = encrypted.as_deref().filter(|key| !key.is_empty()) {
        let key = crate::config::encryption::get_key()?;
        Some(crate::config::encryption::decrypt_with_key(&key, encrypted)? )
    } else {
        plain.as_deref().filter(|key| !key.is_empty()).map(str::to_string)
    };
    Ok((base_url, key))
}

/// OpenAI 流式响应的一行（choices[0].delta.content，末尾可能带 usage）
#[derive(Debug, Deserialize)]
struct StreamChunk {
    choices: Vec<Choice>,
    #[serde(default)]
    usage: Option<Usage>,
}

#[derive(Debug, Deserialize)]
struct Choice {
    delta: Option<Delta>,
    message: Option<Delta>,
}

#[derive(Debug, Deserialize)]
struct Delta {
    #[serde(default)]
    content: Option<String>,
}

/// 完整（非流式）响应
#[derive(Debug, Deserialize)]
struct FullResponse {
    choices: Vec<Choice>,
    #[serde(default)]
    usage: Option<Usage>,
}

fn select_api_credentials<'setting>(
    setting: &'setting Setting,
    cheap_model: Option<&str>,
) -> (&'setting str, &'setting str) {
    let main_base_url = setting.api_base_url.as_deref().unwrap_or_default();
    let main_key = setting.api_key.as_deref().unwrap_or_default();
    let is_cheap = cheap_model
        .map(str::trim)
        .filter(|model| !model.is_empty())
        .map(|model| model == setting.api_model.trim())
        .unwrap_or(false);
    if is_cheap {
        (
            setting.cheap_api_base_url
                .as_deref()
                .map(str::trim)
                .filter(|url| !url.is_empty())
                .unwrap_or(main_base_url),
            setting.cheap_api_key
                .as_deref()
                .filter(|key| !key.is_empty())
                .unwrap_or(main_key),
        )
    } else {
        (main_base_url, main_key)
    }
}

pub async fn run_api_with_setting(
    app: &AppHandle,
    input: &str,
    context: &[Memory],
    setting: &Setting,
    cheap_model: Option<&str>,
    depth: u8,
    self_name: &str,
    user_name: &str,
) -> Result<String, AppError> {
    let (base_url, key) = select_api_credentials(setting, cheap_model);
    run_api(
        app, input, context, base_url, key, &setting.api_model,
        depth, &setting.persona, self_name, user_name,
    ).await.map_err(|error| redact_api_error(error, key))
}

pub async fn run_api_with_setting_and_attachments(
    app: &AppHandle, input: &str, context: &[Memory], setting: &Setting,
    cheap_model: Option<&str>, depth: u8, self_name: &str, user_name: &str,
    attachments: &[crate::types::Attachment],
) -> Result<String, AppError> {
    if attachments.is_empty() {
        return run_api_with_setting(app, input, context, setting, cheap_model, depth, self_name, user_name).await;
    }
    let (base_url, key) = select_api_credentials(setting, cheap_model);
    run_api_with_attachments(app, input, context, base_url, key, &setting.api_model,
        depth, &setting.persona, self_name, user_name, attachments)
        .await.map_err(|error| redact_api_error(error, key))
}

fn redact_api_error(error: AppError, key: &str) -> AppError {
    match error {
        AppError::NetworkError(message) if !key.is_empty() => {
            AppError::NetworkError(message.replace(key, "[已隐藏]"))
        }
        other => other,
    }
}

/// 运行 API 模式：从 Setting 读取 base_url / api_key，构造请求调后端
pub async fn run_api(
    app: &AppHandle,
    input: &str,
    context: &[Memory],
    api_base_url: &str,
    api_key: &str,
    api_model: &str,
    depth: u8,
    persona: &str,
    self_name: &str,
    user_name: &str,
) -> Result<String, AppError> {
    run_api_with_attachments(app, input, context, api_base_url, api_key, api_model,
        depth, persona, self_name, user_name, &[]).await
}

async fn run_api_with_attachments(
    app: &AppHandle, input: &str, context: &[Memory], api_base_url: &str,
    api_key: &str, api_model: &str, depth: u8, persona: &str,
    self_name: &str, user_name: &str, attachments: &[crate::types::Attachment],
) -> Result<String, AppError> {
    if api_base_url.trim().is_empty() {
        return Err(AppError::ConfigError("未配置 API 地址".into()));
    }
    if api_key.trim().is_empty() {
        return Err(AppError::ConfigError("未配置 API Key".into()));
    }

    let url = format!("{}/chat/completions", crate::utils::normalize_v1_url(api_base_url));
    let (temperature, top_p, reasoning_effort) = engine::apply_depth(depth);
    let max_tokens = engine::max_tokens_for_depth(depth, 1024);

    // 构建 messages：系统人格 + 上下文 + 当前输入
    let mut messages: Vec<serde_json::Value> = Vec::new();
    let cfg = crate::config::store::get_config();
    let persona_prompt = engine::persona::build(
        persona, self_name, user_name, cfg.emoji_mode.as_deref(), cfg.language_mix_rate,
    );
    let sys = format!("{}\n{}", persona_prompt, engine::persona::CHAT_RULES);
    messages.push(serde_json::json!({ "role": "system", "content": sys }));
    messages.extend(context.iter().map(|m| {
        serde_json::json!({ "role": m.role, "content": m.content })
    }));
    messages.push(serde_json::json!({ "role": "user", "content": crate::attachments::user_content(input, attachments) }));

    let body = serde_json::json!({
        "model": api_model,
        "messages": messages,
        "stream": true,
        "temperature": temperature,
        "top_p": top_p,
        "max_tokens": max_tokens,
        "reasoning_effort": reasoning_effort,
        // OpenAI 兼容：流式末尾返回 usage 统计（DeepSeek/Qwen 等支持）
        "stream_options": { "include_usage": true },
    });

    let cfg = crate::config::store::get_config();
    let client = crate::engine::net::build_client(&cfg)?;
    let resp = client
        .post(&url)
        .bearer_auth(api_key)
        .json(&body)
        .send()
        .await
        .map_err(|error| AppError::NetworkError(crate::engine::net::connection_message(&cfg, &url, &error)))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let text = if attachments.is_empty() { resp.text().await.unwrap_or_default() }
            else { "附件请求失败，服务端错误详情已隐藏".to_string() };
        return Err(AppError::NetworkError(format!(
            "API 返回 {status}：{text}"
        )));
    }

    // 检查是否真的返回了流式（Content-Type 含 text/event-stream）
    let is_stream = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.contains("text/event-stream"))
        .unwrap_or(false);

    if is_stream {
        let mut full = String::new();
        let mut usage: Option<Usage> = None;
        let mut stream = resp.bytes_stream();
        let mut buf = String::new();

        while let Some(item) = stream.next().await {
            let bytes = item.map_err(AppError::from)?;
            buf.push_str(&String::from_utf8_lossy(&bytes));

            // 按行切分，保留不完整的最后一行
            while let Some(pos) = buf.find('\n') {
                let line = buf[..pos].trim().to_string();
                buf.drain(..=pos);
                let (content, line_usage) = parse_sse_line_full(&line);
                if let Some(part) = content {
                    full.push_str(&part);
                    sender::send_chunk(app, &part)?;
                }
                if let Some(u) = line_usage {
                    usage = Some(u);
                }
            }
        }

        if full.is_empty() {
            return Err(AppError::InternalError("流式响应为空".into()));
        }
        if let Some(u) = usage {
            sender::send_usage(app, &u)?;
        }
        sender::send_end(app)?;
        Ok(full)
    } else {
        // 非流式回退：取完整响应，逐字推送
        let full: FullResponse = resp.json().await.map_err(AppError::from)?;
        let content = full
            .choices
            .into_iter()
            .find_map(|c| c.message.and_then(|m| m.content))
            .unwrap_or_default();

        if content.is_empty() {
            return Err(AppError::InternalError("API 响应无内容".into()));
        }

        for ch in content.chars() {
            sender::send_chunk(app, &ch.to_string())?;
            tokio::time::sleep(std::time::Duration::from_millis(15)).await;
        }
        if let Some(u) = &full.usage {
            if u.total_tokens > 0 {
                sender::send_usage(app, u)?;
            }
        }
        sender::send_end(app)?;
        Ok(content)
    }
}

/// 解析一行 SSE 数据，同时返回 delta.content 和 usage（避免重复解析同一行）
fn parse_sse_line_full(line: &str) -> (Option<String>, Option<Usage>) {
    let line = line.trim();
    if !line.starts_with("data:") {
        return (None, None);
    }
    let data = line["data:".len()..].trim();
    if data == "[DONE]" || data.is_empty() {
        return (None, None);
    }
    match serde_json::from_str::<StreamChunk>(data).ok() {
        Some(chunk) => {
            let content = chunk
                .choices
                .into_iter()
                .find_map(|ch| ch.delta.and_then(|d| d.content))
                .filter(|s| !s.is_empty());
            let usage = chunk.usage.filter(|u| u.total_tokens > 0);
            (content, usage)
        }
        None => (None, None),
    }
}

/// 从一行 SSE 数据解析 usage（仅当该行是 data: 且含 usage 字段；用于流式 token 统计）
fn parse_usage(line: &str) -> Option<Usage> {
    parse_sse_line_full(line).1
}

/// 生成一条 assistant 记忆
pub fn to_memory(id: &str, reply: &str) -> Memory {
    Memory {
        id: id.to_string(),
        role: "assistant".to_string(),
        content: reply.to_string(),
        timestamp: crate::utils::now_str(),
        tags: None,
        summary: None,
        category: None,
        use_count: 0,
    }
}

#[cfg(test)]
mod credential_tests {
    use super::*;

    fn setting_for(model: &str) -> Setting {
        Setting {
            api_base_url: Some("https://main.example/v1".into()),
            api_key: Some("main-secret".into()),
            api_model: model.into(),
            ..Setting::default()
        }
    }

    #[test]
    fn cheap_model_without_credentials_uses_main_credentials() {
        let setting = setting_for("cheap-model");
        assert_eq!(select_api_credentials(&setting, Some("cheap-model")),
            ("https://main.example/v1", "main-secret"));
    }

    #[test]
    fn cheap_model_with_credentials_uses_cheap_credentials() {
        let mut setting = setting_for("cheap-model");
        setting.cheap_api_base_url = Some("https://cheap.example/v1".into());
        setting.cheap_api_key = Some("cheap-secret".into());
        assert_eq!(select_api_credentials(&setting, Some("cheap-model")),
            ("https://cheap.example/v1", "cheap-secret"));
    }

    #[test]
    fn main_model_always_uses_main_credentials() {
        for cheap_url in [None, Some("https://cheap.example/v1"), Some("")] {
            for cheap_key in [None, Some("cheap-secret"), Some("")] {
                let mut setting = setting_for("main-model");
                setting.cheap_api_base_url = cheap_url.map(str::to_string);
                setting.cheap_api_key = cheap_key.map(str::to_string);
                assert_eq!(select_api_credentials(&setting, Some("cheap-model")),
                    ("https://main.example/v1", "main-secret"));
            }
        }
    }

    #[test]
    fn cheap_model_with_only_url_falls_back_to_main_key() {
        let mut setting = setting_for("cheap-model");
        setting.cheap_api_base_url = Some("https://cheap.example/v1".into());
        assert_eq!(select_api_credentials(&setting, Some("cheap-model")),
            ("https://cheap.example/v1", "main-secret"));
    }

    #[test]
    fn cheap_model_with_only_key_falls_back_to_main_url() {
        let mut setting = setting_for("cheap-model");
        setting.cheap_api_key = Some("cheap-secret".into());
        assert_eq!(select_api_credentials(&setting, Some("cheap-model")),
            ("https://main.example/v1", "cheap-secret"));
    }

    #[test]
    fn cheap_model_names_are_compared_after_trimming() {
        let mut setting = setting_for("  cheap-model\t");
        setting.cheap_api_base_url = Some(" https://cheap.example/v1 ".into());
        setting.cheap_api_key = Some("cheap-secret".into());
        assert_eq!(select_api_credentials(&setting, Some("\ncheap-model ")),
            ("https://cheap.example/v1", "cheap-secret"));
    }

    #[test]
    fn cheap_model_with_blank_credentials_uses_main_credentials() {
        let mut setting = setting_for("cheap-model");
        setting.cheap_api_base_url = Some("  \t".into());
        setting.cheap_api_key = Some(String::new());
        assert_eq!(select_api_credentials(&setting, Some("cheap-model")),
            ("https://main.example/v1", "main-secret"));
    }

    #[test]
    fn missing_or_different_cheap_model_never_changes_credentials() {
        let mut setting = setting_for("cheap-model");
        setting.cheap_api_base_url = Some("https://cheap.example/v1".into());
        setting.cheap_api_key = Some("cheap-secret".into());
        for cheap_model in [None, Some(""), Some("  "), Some("Cheap-model"), Some("other")] {
            assert_eq!(select_api_credentials(&setting, cheap_model),
                ("https://main.example/v1", "main-secret"));
        }
    }

    #[test]
    fn api_error_redacts_echoed_credentials() {
        let error = AppError::NetworkError("invalid key: cheap-secret".into());
        let message = redact_api_error(error, "cheap-secret").to_string();
        assert!(!message.contains("cheap-secret"));
        assert!(message.contains("[已隐藏]"));
    }
}

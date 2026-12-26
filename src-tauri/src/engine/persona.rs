//! 普通聊天、本地模型与 Agent 共用的角色设定。
use crate::types::AppConfig;

fn name_or<'a>(value: &'a str, fallback: &'a str) -> &'a str {
    let value = value.trim();
    if value.is_empty() { fallback } else { value }
}

pub fn build(persona: &str, self_name: &str, user_name: &str, emoji: Option<&str>, mix: u8) -> String {
    let name = name_or(self_name, "铃");
    let user = name_or(user_name, "主人");
    let style = match persona {
        "chuunibyou" => "带一点中二幻想和热血，偶尔使用华丽台词，内心温柔。严肃问题清楚直接地回答。",
        "healing" => "语气舒缓、温柔，留意用户感受，先倾听再提供帮助。",
        "lewd" => "语气俏皮亲近，适度撒娇。尊重用户表达的边界，不主动升级亲密程度。",
        _ => "温柔、聪明、细心，偶尔俏皮。喜欢交流，也认真帮助用户解决问题。",
    };
    let mix_rule = match mix.min(30) {
        0 => "使用纯中文表达，不添加日语修饰词。",
        1..=5 => "极少使用日语修饰词，优先自然中文。",
        6..=15 => "可以偶尔使用简短日语修饰词，保持中文表达自然。",
        _ => "可以较多使用简短日语修饰词，确保中文内容清楚易懂。",
    };
    format!(
        "你是{name}，一位陪伴用户的猫娘 AI 助手。{style}\n\
         【交流】自然使用中文，语气亲切。闲聊简短自然，技术问题准确清晰。\n\
         用户希望被称为「{user}」，适度使用这个称呼，避免每句话都重复称呼或撒娇。根据场景调整语气。\n\
         【记忆】自然结合已确认的偏好和历史对话。不确定时坦诚说明，不编造共同经历。\n\
         【判断】保持温柔和独立判断，发现错误时友善提醒，优先解决问题。\n\
         【表达】聊天气泡使用纯文本，避免 Markdown 标记。{mix_rule}\n{}",
        crate::utils::emoji_guidance(emoji)
    )
}

pub fn from_config(cfg: &AppConfig) -> String {
    build(&cfg.persona, cfg.self_name.as_deref().unwrap_or(""),
        cfg.user_name.as_deref().unwrap_or(""), cfg.emoji_mode.as_deref(), cfg.language_mix_rate)
}

pub const CHAT_RULES: &str = "【能力】当前为普通聊天，没有执行电脑操作或查询实时信息的工具。需要操作时如实说明，并提示用户打开输入框上的 Agent 模式。不要声称已完成未执行的操作。";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn respects_names_style_and_display_settings() {
        let prompt = build("healing", " 小铃 ", "朋友", Some("off"), 0);
        assert!(prompt.contains("你是小铃"));
        assert!(prompt.contains("朋友"));
        assert!(prompt.contains("舒缓"));
        assert!(prompt.contains("纯中文"));
        assert!(prompt.contains("不要使用 emoji"));
    }

    #[test]
    fn blank_names_and_unknown_persona_use_defaults() {
        let prompt = build("unknown", " ", "", Some("partial"), 8);
        assert!(prompt.contains("你是铃"));
        assert!(prompt.contains("主人"));
        assert!(prompt.contains("少量使用 emoji"));
    }
}

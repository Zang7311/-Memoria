// 《铃·记忆体》默认配置（AI-7 任务 5）
// 首次启动时用默认值创建配置文件；缺失字段在迁移时也以默认值补齐。
use crate::types::AppConfig;
use crate::config;

/// 返回完整的默认配置
pub fn default_config() -> AppConfig {
    AppConfig {
        proxy_enabled: false,
        proxy_url: None,
        models: Vec::new(),
        config_version: 1,
        theme: "dark".to_string(),
        context_length: 10,
        // 长期记忆按相关性注入 5 条（0 = 关闭长期记忆注入）
        long_term_memory_limit: 5,
        // 难度路由：留空 = 关闭（所有消息都用 api_model）
        cheap_model: None,
        cheap_api_base_url: None,
        cheap_api_key_plain: None,
        cheap_api_key_encrypted: None,
        // AI 难度/视觉判断：默认关闭，确保旧配置行为不变
        ai_router: false,
        // 任务完成自检：默认开启，但只对「调用过工具」的任务生效
        self_check_enabled: true,
        // 多步任务先给你看计划再执行：默认开启（只对 2 步以上的任务生效）
        agent_plan_confirm: true,
        api_base_url: None,
        api_key_encrypted: None,
        api_key_plain: None,
        api_model: "gpt-3.5-turbo".to_string(),
        // 视觉模型留空 = 回退主模型；用户可填 glm-4v 等多模态模型
        vision_model: None,
        model_mode: "script".to_string(),
        depth: 2,
        language_mix_rate: 8,
        floating_ball_mode: "avatar".to_string(),
        // 桌宠默认关闭：150% 缩放等环境下透明小窗的 WebView 内容会偏移（已知技术债，
        // 见 ROADMAP「桌宠渲染」），先别默认弹出来碍眼；设置页开启前会看到提示。
        floating_ball_enabled: false,
        floating_ball_size: 200,
        floating_ball_opacity: 1.0,
        floating_ball_breathing: true,
        floating_ball_flash: true,
        floating_ball_chatter: true,
        floating_ball_position: (0, 0),
        // 原生桌宠默认开：它是这一版的主打功能，装了就该看见；不想看就在设置页关掉。
        // 没打包资源（开发态）或找不到程序时只是不启动，不会报错弹窗。
        native_pet_enabled: true,
        last_pet_style: None,
        native_pet_speech: true,
        monitor_enabled: true,
        monitor_frequency: 3,
        // ⚠️ 架构债务：monitor_rules / toolbox_items 归 AI-6 管理，AI-7 默认空
        monitor_rules: Vec::new(),
        toolbox_items: Vec::new(),
        hotkey: "Ctrl+Alt+L".to_string(),
        autostart: false,
        data_path: config::default_data_path(),
        first_launch: true,
        plugin_enabled: true,
        enabled_plugins: Vec::new(),
        self_name: Some("铃".to_string()),
        user_name: Some("主人".to_string()),
        persona: "daily".to_string(),
        master_password_salt: None,
        has_master_password: false,
        master_password_check: None,
        accent_color: None,
        danger_color: None,
        bg_color: None,
        bg_image: None,
        avatar_suzu: None,
        avatar_user: None,
        ui_radius: None,
        bubble_user_color: None,
        bubble_suzu_color: None,
        ui_themes: None,
        run_as_admin: false,
        emoji_mode: None,
        ai_toolbox: false,
        // —— AI-9 快捷指令（默认空，用户自行创建）——
        quick_commands: Vec::new(),
        search_mode: "bigram".to_string(),
        // —— Agent 权限开关（默认全关，需用户在设置页显式开启）——
        agent_allow_download: false,
        agent_allow_software: false,
        agent_allow_file_write: false,
        agent_allow_shell: false,
        agent_allow_tool_forge: false,
    }
}

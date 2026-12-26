// 《铃·记忆体》全局类型定义
// 任务书 3.1 要求：这些类型供所有 Store 与后续 AI 共享

/** 单条对话消息 */
export interface Message {
  id: string
  role: 'user' | 'assistant'
  content: string
  timestamp: string
  attachments?: AttachmentMeta[]
}

export interface AttachmentMeta {
  kind: 'image' | 'text'
  name: string
}

export interface SubAgentEvent {
  request_id: string
  sub_id: string
  goal: string
  status: string
  summary: string
}

/** 计划卡里的一步（后端规划器拆出的子任务） */
export interface PlanStep {
  step: number
  goal: string
  tool_hint?: string | null
}

/** 后端推送的「计划待确认」请求（4️⃣ 先规划后执行） */
export interface AgentPlanRequest {
  request_id: string
  plan_id: string
  steps: PlanStep[]
  /** 等待用户回应的秒数，超时后后端按原计划继续 */
  wait_seconds: number
}

export interface Attachment extends AttachmentMeta {
  mime: string
  data: string
  size: number
}

/** 一条记忆 */
export interface Memory {
  id: string
  role: 'user' | 'assistant'
  content: string
  timestamp: string
  tags?: string[]
  summary?: string
  /** 记忆分类（记忆中心） */
  category?: string | null
  /** 使用次数（被上下文引用次数） */
  use_count?: number
}

/** 已注册的 Agent 自制工具 */
export interface ForgedTool {
  id: string
  name: string
  description: string
  params: Record<string, unknown>
  language: 'python' | 'powershell' | 'node' | string
  code: string
  created_at: number
  call_count: number
  last_error?: string | null
  enabled: boolean
}

/** 应用设置 */
export interface Setting {
  theme: 'light' | 'dark'
  contextLength: number // 默认 10
  apiBaseUrl?: string
  apiKey?: string
  modelMode: 'script' | 'api' | 'local' // 默认 'script'
  depth: 1 | 2 | 3 | 4 // 默认 2
}

/** 模型模式中文名映射（可选，便于 UI 展示）——人话版（D 批次文案统一） */
export const MODEL_MODE_LABEL: Record<Setting['modelMode'], string> = {
  script: '离线模式',
  api: '云端AI',
  local: '本地AI',
}

// ==================== AI-4 记忆系统（与 Rust 端契约对齐） ====================

/** 获取记忆列表的请求 */
export interface GetMemoriesRequest {
  limit?: number
  keyword?: string
  set_name?: string
}

/** 获取记忆列表的响应 */
export interface GetMemoriesResponse {
  memories: Memory[]
  total: number
}

/** 删除记忆的响应 */
export interface DeleteMemoryResponse {
  success: boolean
  message: string
}

// ==================== AI-5 插件系统（与 Rust 端契约对齐） ====================

/** 技能参数定义 */
export interface SkillParam {
  name: string
  type: string // "string" | "number" | "boolean" | "file"
  required: boolean
  description: string
}

/** 插件注册的技能 */
export interface Skill {
  name: string
  description: string
  parameters: SkillParam[]
  /** js:<name> | command:<命令> | builtin:<动作> */
  action: string
}

/** 插件清单 */
export interface PluginManifest {
  main: string
  skills: Skill[]
  permissions: string[]
  hermes_compatible: boolean
}

/** 一个已安装的插件 */
export interface Plugin {
  id: string
  name: string
  version: string
  author: string
  description: string
  enabled: boolean
  path: string
  manifest: PluginManifest
  /** 用户实际授予的权限列表（后端注册表同步） */
  granted?: string[]
}

/** 列出插件响应 */
export interface ListPluginsResponse {
  plugins: Plugin[]
}

/** 执行技能请求/响应 */
export interface ExecuteSkillRequest {
  skill_name: string
  params: Record<string, unknown>
}
export interface ExecuteSkillResponse {
  success: boolean
  result?: string
  error?: string
}

/** 权限中文说明（与 Rust 端 ALL_PERMISSIONS 对应） */
export const PERMISSION_LABELS: Record<string, string> = {
  'file.read': '读取文件',
  'file.write': '写入文件',
  network: '网络请求',
  browser: '浏览器控制',
  clipboard: '剪贴板读写',
  system: '系统命令（高风险，默认禁用）',
  advanced: '高级 JS 能力（预留）',
}

// ==================== AI-6 桌面交互（与 Rust 端契约对齐） ====================

/** 当前前台窗口信息 */
export interface WindowInfo {
  app_name: string
  window_title: string
  is_fullscreen: boolean
  is_foreground: boolean
}

/** 屏幕监测规则 */
export interface ScreenMonitorRule {
  id: string
  app_name: string // 支持通配符 *
  trigger_reply: string
  enabled: boolean
  cooldown_seconds: number
}

/** 工具箱条目 */
export interface ToolboxItem {
  id: string
  name: string
  icon: string // emoji 或名称
  command: string
  enabled: boolean
  /** 是否需要输入参数（点击先弹输入框） */
  needs_input?: boolean
  input_label?: string | null
  input_placeholder?: string | null
  /** 声明的依赖 id 列表（如 ["ffmpeg"]），由统一 DependencyManager 检查 */
  dependencies?: string[]
  /** 组合工具（模块化）：非空 = 按顺序执行各步骤；空/缺省 = 单命令工具 */
  steps?: QuickCommandStep[]
}

/** 获取监测状态 + 规则列表响应 */
export interface GetMonitorRulesResponse {
  rules: ScreenMonitorRule[]
  enabled: boolean
  interval_seconds: number
  available: boolean
}

// ==================== AI-9 快捷指令系统 ====================

/** 快捷指令中的单步动作 */
export interface QuickCommandStep {
  /** 动作标识：volume / music / power-balanced / power-high / power-saver 或工具箱工具 id */
  tool: string
  /** 该步可选输入（音量数值 / 音乐文件路径） */
  input?: string | null
}

/** 一条快捷指令 */
export interface QuickCommand {
  id: string
  /** 指令名，如「晚安模式」 */
  name: string
  steps: QuickCommandStep[]
  /** 执行完后铃说的话 */
  say?: string | null
}

/** 列出快捷指令响应 */
export interface ListQuickCommandsResponse {
  commands: QuickCommand[]
}

/** 执行快捷指令响应 */
export interface ExecuteQuickCommandResponse {
  success: boolean
  results: string[]
  say?: string | null
  error?: string | null
}

/** 执行工具箱命令响应 */
export interface ExecuteToolboxResponse {
  success: boolean
  output?: string
  error?: string
}

/** 监测触发事件（气泡弹窗） */
export interface MonitorTriggerEvent {
  app_name: string
  window_title: string
  reply: string
  rule_id: string
}

// ==================== AI-7 配置与诊断（与 Rust 端契约对齐，snake_case） ====================

/** 全局配置（对应 Rust AppConfig）。monitor_rules/toolbox_items 归 AI-6 管理，AI-7 不持久化 */
export interface ModelSlot {
  id: string
  name: string
  base_url?: string | null
  roles: string[]
  enabled: boolean
  has_api_key?: boolean
}

export interface AppConfig {
  proxy_enabled?: boolean
  proxy_url?: string | null
  models?: ModelSlot[]
  config_version: number
  theme: 'light' | 'dark' | string
  context_length: number
  /** 长期记忆注入条数：按相关性检索后注入这么多条（0 = 完全不注入长期记忆） */
  long_term_memory_limit: number
  /** 难度路由用的便宜模型名：留空 = 关闭路由（所有消息都走 api_model） */
  cheap_model?: string | null
  /** 视觉模型名：消息带图或 AI 判断需要看图时使用（留空 = 仍用主力模型） */
  vision_model?: string | null
  /** 是否使用一次廉价 AI 调用判断难度和视觉需求；未填写 cheap_model 时不生效 */
  ai_router?: boolean
  /** Agent 任务完成后自检（只对「调用过工具」的任务生效，纯聊天零开销） */
  self_check_enabled: boolean
  /** 多步任务先给你看计划、可改再执行（只对 2 步以上的任务生效） */
  agent_plan_confirm?: boolean
  api_base_url?: string | null
  cheap_api_base_url?: string | null
  has_cheap_api_key?: boolean
  /**
   * 是否已配置 API Key（明文或密文任一存在）。
   * 后端 get_config 不再下发 api_key_plain / api_key_encrypted —— Key 明文与密文
   * 都不出后端，前端只拿布尔标记。要改 Key 走 update_config 的 api_key 字段。
   */
  has_api_key?: boolean
  /** 是否为未加密的明文存储（用于提示「未加密」，不含 Key 内容本身） */
  has_plain_key?: boolean
  /** API 模型名（如 gpt-4o-mini / deepseek-chat） */
  api_model?: string
  model_mode: 'script' | 'api' | 'local' | string
  depth: number
  language_mix_rate: number
  floating_ball_mode: 'avatar' | 'simple' | 'live2d' | string
  /** 是否启用悬浮球 */
  floating_ball_enabled: boolean
  /** 悬浮球大小（px） */
  floating_ball_size: number
  /** 悬浮球透明度（0~1） */
  floating_ball_opacity: number
  /** 是否开启呼吸动画 */
  floating_ball_breathing: boolean
  /** 是否开启消息闪烁 */
  floating_ball_flash: boolean
  /** 桌宠是否偶尔自言自语（默认开） */
  floating_ball_chatter?: boolean
  floating_ball_position: [number, number]
  /**
   * 原生桌宠（pet-native.exe，Live2D 独立进程）是否随应用启动。
   * 跟上面的悬浮球不是一回事：悬浮球是应用内 WebView 小窗，这个是随安装包分发的独立程序。
   */
  native_pet_enabled?: boolean
  /** 铃回话时让桌宠头顶冒气泡 */
  native_pet_speech?: boolean
  monitor_enabled: boolean
  monitor_frequency: number
  monitor_rules: ScreenMonitorRule[]
  toolbox_items: ToolboxItem[]
  hotkey: string
  autostart: boolean
  data_path: string
  first_launch: boolean
  plugin_enabled: boolean
  enabled_plugins: string[]
  self_name?: string | null
  user_name?: string | null
  /** 形象人格（daily 日常 / chuunibyou 中二 / healing 治愈 / lewd 涩涩） */
  persona?: string
  master_password_salt?: string | null
  has_master_password: boolean
  /** 外观自定义（用户可自行调整，均选填） */
  accent_color?: string | null
  bg_color?: string | null
  bg_image?: string | null
  avatar_suzu?: string | null
  avatar_user?: string | null
  ui_radius?: number | null
  bubble_user_color?: string | null
  bubble_suzu_color?: string | null
  danger_color?: string | null
  ui_themes?: UiThemePreset[] | null
  run_as_admin?: boolean
  emoji_mode?: string | null
  ai_toolbox?: boolean
  /** —— AI-9 快捷指令列表 —— */
  quick_commands?: QuickCommand[]
  /** Agent 权限：允许下载文件（默认 false） */
  agent_allow_download?: boolean
  /** Agent 权限：允许安装/卸载软件（默认 false） */
  agent_allow_software?: boolean
  /** Agent 权限：允许写入/删除文件（默认 false） */
  agent_allow_file_write?: boolean
  /** Agent 权限：允许执行系统命令（最高危，默认 false） */
  agent_allow_shell?: boolean
  /** Agent 自己编写小工具权限（默认关闭） */
  agent_allow_tool_forge?: boolean
}

/** 一套完整的外观自定义组合（用户命名保存，可一键切换） */
export interface UiThemePreset {
  name: string
  accent_color: string
  danger_color?: string | null
  bg_color: string
  bg_image?: string | null
  bubble_user_color: string
  bubble_suzu_color: string
  ui_radius: number
  avatar_suzu?: string | null
}

export interface GetConfigResponse {
  config: AppConfig
}

/** 测试 API 连接响应 */
export interface TestConnectionResponse {
  success: boolean
  message: string
}

/** Token 用量（API 模式流式统计，会话底部显示） */
export interface ChatUsage {
  prompt_tokens: number
  completion_tokens: number
  total_tokens: number
}

/** 本次回复的选模型情况（显示调用状态用） */
export interface ChatRouteInfo {
  session_id: string | null
  request_id: string
  /** ai = AI 判断决定；local = AI 没给结果回退本地；off = 未开启 AI 判断 */
  source: 'ai' | 'local' | 'off'
  /** true = 闲聊，false = 要干活 */
  easy: boolean
  /** 是否需要看图片/屏幕 */
  needs_vision: boolean
  /** 实际使用的模型名 */
  model: string
}

/** Ollama 本地 AI 检测结果 */
export interface DetectOllamaResponse {
  installed: boolean
  running: boolean
  cli_available: boolean
  models: string[]
}

/** 显卡显存信息 */
export interface GpuVram {
  name: string
  vram_mb: number
}

// ==================== 多会话管理（收尾工程师批次3） ====================

/** 会话元信息（会话标签/历史列表展示） */
export interface SessionMeta {
  id: string
  title: string
  created_at: string
  updated_at: string
  message_count: number
}

/** 一个会话（元信息 + 完整消息流） */
export interface Session {
  meta: SessionMeta
  messages: Message[]
}

/** 更新配置请求（增量，null 表示清除字段） */
export interface UpdateConfigRequest {
  updates: Record<string, unknown>
}

export interface ExportConfigResponse {
  success: boolean
  path?: string
  error?: string
}

export interface ImportConfigRequest {
  path: string
}

export type LogLevel = 'trace' | 'debug' | 'info' | 'warn' | 'error'

export interface GetLogsRequest {
  limit?: number
  level?: LogLevel
  keyword?: string
  offset?: number
}

export interface GetLogsResponse {
  logs: string[]
  total: number
}

export interface ExportDiagnosticRequest {
  include_logs: boolean
  include_config: boolean
  include_system_info: boolean
}

export interface ExportDiagnosticResponse {
  success: boolean
  file_path?: string
  error?: string
}

export interface DiskInfo {
  name: string
  total_gb: number
  available_gb: number
}

export interface SystemInfo {
  cpu_name: string
  cpu_cores: number
  cpu_usage: number
  memory_total_mb: number
  memory_used_mb: number
  os_name: string
  os_version: string
  app_version: string
  disks: DiskInfo[]
}

export interface SystemInfoResponse {
  info: SystemInfo
}

export interface MasterPasswordStatus {
  has_master_password: boolean
  unlocked: boolean
}

// ==================== AI-8 网络与同步（与 Rust 端契约对齐） ====================

/** 局域网内的一台「铃」设备 */
export interface SyncDevice {
  device_id: string
  device_name: string
  ip: string
  port: number
  last_seen: string
  /** udp 自动发现 / manual 手动添加 */
  source?: string
}

/** 同步请求（增量同步时间戳） */
export interface SyncRequest {
  device_id: string
  set_name: string
  last_sync_time?: string | null
}

/** 同步数据包（TCP 传输，记忆内容已加密） */
export interface SyncPayload {
  device_id: string
  set_name: string
  encrypted_data: string
  checksum: string
  incremental: boolean
}

/** 同步响应 */
export interface SyncResponse {
  success: boolean
  message: string
  synced_count: number
  conflict_resolved: boolean
}

/** 发现设备响应 */
export interface DiscoverDevicesResponse {
  devices: SyncDevice[]
}

/** 启动同步请求 */
export interface StartSyncRequest {
  target_device: string
  set_name: string
  manual_ip?: string | null
  manual_port?: number | null
}

/** 启动同步响应 */
export interface StartSyncResponse {
  success: boolean
  message: string
  synced_count: number
}

/** 版本信息 */
export interface VersionInfo {
  current_version: string
  latest_version: string
  release_url: string
  release_notes: string
  is_outdated: boolean
}

// ==================== Agent 模式（与 Rust 端契约对齐） ====================

/** Agent 运行请求 */
export interface AgentRunRequest {
  task: string
  request_id: string
  max_steps: number
  progress_events: boolean
}

/** Agent 运行响应 */
export interface AgentRunResponse {
  success: boolean
  final_reply: string | null
  steps: number
  error: string | null
  /** 是否被用户主动中断（true = 用户点了停止，不是错误） */
  interrupted: boolean
}

/** 检查更新响应 */
export interface CheckUpdateResponse {
  has_update: boolean
  version_info?: VersionInfo | null
  error?: string | null
}

/** 网络状态 */
export type NetworkStatus = 'online' | 'offline' | 'unknown'

/** 获取网络状态响应 */
export interface GetNetworkStatusResponse {
  status: NetworkStatus
}

/** 同步进度事件（后端推送） */
export interface SyncProgressEvent {
  current: number
  total: number
  phase: string // send / receive / done
}

/** 同步历史记录 */
export interface SyncHistoryEntry {
  time: string
  device: string
  set_name: string
  success: boolean
  message: string
  synced_count: number
}

/** 同步状态 */
export interface SyncStatus {
  status: 'idle' | 'discovering' | 'syncing' | 'done' | 'error'
  progress: number
  message?: string | null
  history: SyncHistoryEntry[]
}

/** 网络状态变化事件（后端推送） */
export interface NetworkStatusEvent {
  status: NetworkStatus
}

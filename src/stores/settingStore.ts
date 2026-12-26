// 《铃·记忆体》设置 Store（useSettingStore）AI-7 完整实现
// 对应后端 AppConfig，提供加载/更新/重置/导入导出。
// 数据源统一走 IPC get_config / update_config，不直接操作文件。
import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import type { AppConfig, MasterPasswordStatus, ModelSlot, UiThemePreset } from '../types'
import { THEME_DEFAULT } from '../styles/theme-defaults'
import {
  exportConfig,
  getConfig,
  importConfig,
  masterPasswordStatus,
  resetConfig,
  saveModelSlotKey,
  setMasterPassword,
  unlock,
  updateConfig,
} from '../utils/tauri'

export const useSettingStore = defineStore('setting', () => {
  // —— 配置状态（与 AppConfig 对应，snake_case）——
  const loaded = ref(false)
  const proxyEnabled = ref(false)
  const proxyUrl = ref<string | null>(null)
  const models = ref<ModelSlot[]>([])
  const firstLaunch = ref(true)
  const theme = ref<'light' | 'dark' | 'win10' | 'edge' | 'minimal' | 'ios-flat' | 'ios-glass'>('dark')
  // —— 外观自定义（用户可自行调整，持久化到 config.json）——
  const accentColor = ref<string | null>(null)
  const dangerColor = ref<string | null>(null)
  const bgColor = ref<string | null>(null)
  const bgImage = ref<string | null>(null)
  const avatarSuzu = ref<string | null>(null)
  const avatarUser = ref<string | null>(null)
  const uiRadius = ref<number | null>(null)
  const bubbleUserColor = ref<string | null>(null)
  const bubbleSuzuColor = ref<string | null>(null)
  const uiThemes = ref<UiThemePreset[] | null>(null)
  const runAsAdmin = ref(false)
  const emojiMode = ref<'off' | 'partial' | 'all'>('off')
  const aiToolbox = ref(false)
  // Agent 权限开关（默认 false，需用户主动授权）
  const agentAllowDownload = ref(false)
  const agentAllowSoftware = ref(false)
  const agentAllowFileWrite = ref(false)
  const agentAllowShell = ref(false)
  const agentAllowToolForge = ref(false)
  const contextLength = ref(10)
  /** 长期记忆注入条数（按相关性检索后注入；0 = 不注入） */
  const longTermMemoryLimit = ref(5)
  /** 难度路由用的便宜模型名（空 = 关闭路由，所有消息走 apiModel） */
  const cheapModel = ref<string | null>(null)
  /** 视觉模型名（留空 = 需要看图时仍用主力模型） */
  const visionModel = ref<string | null>(null)
  /** 是否用 AI 判断难度和视觉需求（未填写 cheapModel 时不生效） */
  const aiRouter = ref(false)
  /** Agent 任务完成后自检（只对调用过工具的任务生效，默认开） */
  const selfCheckEnabled = ref(true)
  /** 多步任务先给主人看计划、可改再执行（默认开） */
  const agentPlanConfirm = ref(true)
  const apiBaseUrl = ref<string | null>(null)
  const cheapApiBaseUrl = ref<string | null>(null)
  const hasCheapApiKey = ref(false)
  /** 是否已配置 API Key（明文或密文任一存在）。后端只下发布尔，不下发 Key 内容 */
  const _hasApiKey = ref<boolean>(false)
  /** 明文 API Key 是否存在（只存布尔，不把明文落地到前端内存） */
  const _apiKeyPlain = ref<boolean>(false)
  /** 是否已配置 API Key（只读布尔） */
  const hasApiKey = computed(() => !!_hasApiKey.value)
  /** 是否存在明文 API Key（只读布尔，不暴露明文内容） */
  const hasPlainKey = computed(() => !!_apiKeyPlain.value)
  /** API 模型名 */
  const apiModel = ref('gpt-3.5-turbo')
  const modelMode = ref<'script' | 'api' | 'local'>('script')
  const depth = ref(2)
  const languageMixRate = ref(8)
  const floatingBallMode = ref<'avatar' | 'simple' | 'live2d'>('avatar')
  const floatingBallEnabled = ref(false)
  const floatingBallSize = ref(200) // 与后端默认 200 一致，避免冷启动窗口尺寸从 100 突变到 200
  const floatingBallOpacity = ref(1.0)
  const floatingBallBreathing = ref(false)
  const floatingBallFlash = ref(true)
  const floatingBallChatter = ref(true)
  const floatingBallPosition = ref<[number, number]>([0, 0])
  /** 原生桌宠（独立进程 + Live2D）是否随应用启动 */
  const nativePetEnabled = ref(true)
  /** 铃回话时让桌宠头顶冒气泡 */
  const nativePetSpeech = ref(true)
  const monitorEnabled = ref(true)
  const monitorFrequency = ref(3)
  const hotkey = ref('Ctrl+Alt+L')
  const autostart = ref(false)
  const dataPath = ref('')
  const pluginEnabled = ref(true)
  const selfName = ref('铃')
  const userName = ref('主人')
  // 形象人格（daily 日常 / chuunibyou 中二 / healing 治愈 / lewd 涩涩）
  const persona = ref('daily')
  // —— 主密码状态 ——
  const hasMasterPassword = ref(false)
  const unlocked = ref(false)

  // —— 从后端同步完整配置到本地 ——
  function applyConfig(c: AppConfig) {
    proxyEnabled.value = c.proxy_enabled ?? false
    proxyUrl.value = c.proxy_url ?? null
    models.value = (c.models ?? []).map((slot) => ({ ...slot, roles: [...slot.roles] }))
    firstLaunch.value = c.first_launch
    theme.value = (c.theme as 'light' | 'dark' | 'win10' | 'edge' | 'minimal' | 'ios-flat' | 'ios-glass') || 'dark'
    accentColor.value = c.accent_color ?? null
    dangerColor.value = c.danger_color ?? null
    bgColor.value = c.bg_color ?? null
    bgImage.value = c.bg_image ?? null
    avatarSuzu.value = c.avatar_suzu ?? null
    avatarUser.value = c.avatar_user ?? null
    uiRadius.value = c.ui_radius ?? null
    bubbleUserColor.value = c.bubble_user_color ?? null
    bubbleSuzuColor.value = c.bubble_suzu_color ?? null
    uiThemes.value = c.ui_themes ?? null
    runAsAdmin.value = c.run_as_admin ?? false
    emojiMode.value = (c.emoji_mode as 'off' | 'partial' | 'all') || 'off'
    aiToolbox.value = c.ai_toolbox ?? false
    agentAllowDownload.value = c.agent_allow_download ?? false
    agentAllowSoftware.value = c.agent_allow_software ?? false
    agentAllowFileWrite.value = c.agent_allow_file_write ?? false
    agentAllowShell.value = c.agent_allow_shell ?? false
    agentAllowToolForge.value = c.agent_allow_tool_forge ?? false
    contextLength.value = (typeof c.context_length === 'number' && c.context_length > 0) ? Math.min(c.context_length, 100) : 10
    // 0 是合法值（表示不注入长期记忆），所以判据用 >= 0 而不是 > 0
    longTermMemoryLimit.value = (typeof c.long_term_memory_limit === 'number' && c.long_term_memory_limit >= 0) ? Math.min(c.long_term_memory_limit, 20) : 5
    cheapModel.value = c.cheap_model ?? null
    visionModel.value = c.vision_model ?? null
    aiRouter.value = c.ai_router ?? false
    selfCheckEnabled.value = c.self_check_enabled ?? true
    agentPlanConfirm.value = c.agent_plan_confirm ?? true
    apiBaseUrl.value = c.api_base_url ?? null
    cheapApiBaseUrl.value = c.cheap_api_base_url ?? null
    hasCheapApiKey.value = !!c.has_cheap_api_key
    _hasApiKey.value = !!c.has_api_key
    _apiKeyPlain.value = !!c.has_plain_key
    apiModel.value = models.value.find((slot) => slot.enabled && slot.roles.includes('main'))?.name ?? c.api_model ?? 'gpt-3.5-turbo'
    modelMode.value = (c.model_mode as 'script' | 'api' | 'local') || 'script'
    depth.value = ([1, 2, 3, 4] as number[]).includes(c.depth) ? c.depth : 2
    languageMixRate.value = (typeof c.language_mix_rate === 'number') ? Math.min(Math.max(c.language_mix_rate, 0), 30) : 8
    floatingBallMode.value = (c.floating_ball_mode as 'avatar' | 'simple' | 'live2d') || 'avatar'
    floatingBallEnabled.value = c.floating_ball_enabled ?? false
    floatingBallSize.value = c.floating_ball_size ?? 200
    floatingBallOpacity.value = c.floating_ball_opacity ?? 1.0
    floatingBallBreathing.value = c.floating_ball_breathing ?? true
    floatingBallFlash.value = c.floating_ball_flash ?? true
    floatingBallChatter.value = c.floating_ball_chatter ?? true
    floatingBallPosition.value = c.floating_ball_position ?? [0, 0]
    nativePetEnabled.value = c.native_pet_enabled ?? true
    nativePetSpeech.value = c.native_pet_speech ?? true
    monitorEnabled.value = c.monitor_enabled
    monitorFrequency.value = c.monitor_frequency
    hotkey.value = c.hotkey
    autostart.value = c.autostart
    dataPath.value = c.data_path
    pluginEnabled.value = c.plugin_enabled
    selfName.value = c.self_name ?? '铃'
    userName.value = c.user_name ?? '主人'
    persona.value = c.persona ?? 'daily'
    hasMasterPassword.value = c.has_master_password
    loaded.value = true
  }

  /** 从后端加载完整配置（App.vue 启动时调用） */
  async function loadConfig() {
    const res = await getConfig()
    applyConfig(res.config)
    // 同步主密码解锁状态
    try {
      const st = await masterPasswordStatus()
      unlocked.value = st.unlocked
      hasMasterPassword.value = st.has_master_password
    } catch { /* 忽略 */ }
  }

  /** 增量更新配置并刷新本地状态 */
  async function update(updates: Record<string, unknown>) {
    const res = await updateConfig(updates)
    applyConfig(res.config)
    return res.config
  }

  /** 切换主题（持久化） */
  async function toggleTheme() {
    const next = theme.value === 'dark' ? 'light' : 'dark'
    await update({ theme: next })
  }

  /** 设置指定主题（暗/亮 + 5 套 UI 风格：win10/edge/minimal/ios-flat/ios-glass） */
  async function setTheme(t: 'light' | 'dark' | 'win10' | 'edge' | 'minimal' | 'ios-flat' | 'ios-glass') {
    theme.value = t
    await update({ theme: t })
  }

  /** 把组合值应用到当前字段（不写盘） */
  function applyPreset(p: UiThemePreset) {
    accentColor.value = p.accent_color || null
    dangerColor.value = p.danger_color ?? null
    bgColor.value = p.bg_color || null
    bgImage.value = p.bg_image ?? null
    bubbleUserColor.value = p.bubble_user_color || null
    bubbleSuzuColor.value = p.bubble_suzu_color || null
    uiRadius.value = p.ui_radius ?? null
    avatarSuzu.value = p.avatar_suzu ?? null
  }

  /** 把当前外观自定义另存为一套命名主题组合（同名覆盖） */
  async function saveThemePreset(name: string): Promise<UiThemePreset> {
    const preset: UiThemePreset = {
      name,
      accent_color: accentColor.value ?? THEME_DEFAULT.accent,
      danger_color: dangerColor.value,
      bg_color: bgColor.value ?? THEME_DEFAULT.background,
      bg_image: bgImage.value,
      bubble_user_color: bubbleUserColor.value ?? THEME_DEFAULT.bubbleUser,
      bubble_suzu_color: bubbleSuzuColor.value ?? THEME_DEFAULT.bubbleSuzu,
      ui_radius: uiRadius.value ?? 12,
      avatar_suzu: avatarSuzu.value,
    }
    const themes = uiThemes.value ?? []
    const idx = themes.findIndex((t) => t.name === name)
    if (idx >= 0) themes[idx] = preset
    else themes.push(preset)
    uiThemes.value = themes
    await update({ ui_themes: themes })
    return preset
  }

  /** 一键切换到指定主题组合（加载并持久化） */
  async function switchThemePreset(name: string) {
    const p = (uiThemes.value ?? []).find((t) => t.name === name)
    if (!p) return
    applyPreset(p)
    await update({
      accent_color: p.accent_color || null,
      danger_color: p.danger_color ?? null,
      bg_color: p.bg_color || null,
      bg_image: p.bg_image ?? null,
      bubble_user_color: p.bubble_user_color || null,
      bubble_suzu_color: p.bubble_suzu_color || null,
      ui_radius: p.ui_radius ?? null,
      avatar_suzu: p.avatar_suzu ?? null,
    })
  }

  /** 删除指定主题组合 */
  async function deleteThemePreset(name: string) {
    uiThemes.value = (uiThemes.value ?? []).filter((t) => t.name !== name)
    await update({ ui_themes: uiThemes.value })
  }

  /** 保存 API Key 明文（后端按主密码状态决定：已解锁→加密存储，未设置→明文存储） */
  async function saveApiKey(plain: string) {
    await update({ api_key: plain })
  }

  async function saveCheapApiKey(plain: string) {
    await update({ cheap_api_key: plain })
  }

  async function saveSlotKey(slotId: string, plain: string) {
    await saveModelSlotKey(slotId, plain)
    await loadConfig()
  }

  /** 重置所有配置为默认（保留主密码与已加密 Key） */
  async function resetAll() {
    const res = await resetConfig()
    applyConfig(res.config)
    return res.config
  }

  /** 导出配置为 JSON 文件 */
  async function exportToFile() {
    return await exportConfig()
  }

  /** 从 JSON 文件导入配置 */
  async function importFromFile(path: string) {
    const res = await importConfig(path)
    applyConfig(res.config)
    return res.config
  }

  // —— 主密码 ——
  /** 设置主密码（首次引导 / 修改） */
  async function setupMasterPassword(password: string) {
    await setMasterPassword(password)
    hasMasterPassword.value = true
    unlocked.value = true
  }

  /** 解锁 */
  async function unlockVault(password: string) {
    await unlock(password)
    unlocked.value = true
  }

  /** 查询主密码状态 */
  async function refreshMasterStatus(): Promise<MasterPasswordStatus> {
    const st = await masterPasswordStatus()
    hasMasterPassword.value = st.has_master_password
    unlocked.value = st.unlocked
    return st
  }

  return {
    proxyEnabled, proxyUrl,
    loaded, firstLaunch, models, saveSlotKey,
    theme, contextLength, longTermMemoryLimit, cheapModel, visionModel, aiRouter, selfCheckEnabled, agentPlanConfirm, apiBaseUrl, cheapApiBaseUrl, hasCheapApiKey, hasApiKey, hasPlainKey, apiModel, modelMode, depth,
    accentColor, dangerColor, bgColor, bgImage, avatarSuzu, avatarUser, uiRadius,
    bubbleUserColor, bubbleSuzuColor, uiThemes,
    runAsAdmin,
    emojiMode, aiToolbox,
    agentAllowDownload, agentAllowSoftware, agentAllowFileWrite, agentAllowShell, agentAllowToolForge,
    saveThemePreset, switchThemePreset, deleteThemePreset,
    languageMixRate, floatingBallMode, floatingBallEnabled, floatingBallSize, floatingBallOpacity, floatingBallBreathing, floatingBallFlash, floatingBallChatter, floatingBallPosition, monitorEnabled,
    nativePetEnabled,
    nativePetSpeech,
    monitorFrequency, hotkey, autostart, dataPath, pluginEnabled, selfName, userName, persona,
    hasMasterPassword, unlocked,
    applyConfig, loadConfig, update, toggleTheme, setTheme, saveApiKey, saveCheapApiKey, resetAll,
    exportToFile, importFromFile, setupMasterPassword, unlockVault, refreshMasterStatus,
  }
})

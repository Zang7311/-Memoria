<!-- 设置 · 形象
     VBIL 虚拟形象（既有组件整页嵌入） / 个性化 / 桌宠（Live2D 或圆球，二选一） / 外观与主题组合 -->
<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import AppButton from '../ui/AppButton.vue'
import AppCard from '../ui/AppCard.vue'
import AppField from '../ui/AppField.vue'
import AppInput from '../ui/AppInput.vue'
import AppStatusDot from '../ui/AppStatusDot.vue'
import AppSwitch from '../ui/AppSwitch.vue'
import AppTabs from '../ui/AppTabs.vue'
import VBILSettings from '../../views/VBILSettings.vue'
import { useMilestoneStore } from '../../stores/milestoneStore'
import { useSettingStore } from '../../stores/settingStore'
import { toastErr, toastOk } from '../../utils/toast'
import { nativePetConfig, nativePetRestart, nativePetStatus, nativePetSync, saveUiImage, type NativePetStatus } from '../../utils/tauri'
import { useDesktopStore } from '../../stores/desktopStore'
import { ensureSettingsLoaded } from './shared'
import { registerSettingsDraft } from './drafts'

const props = withDefaults(defineProps<{ section?: 'chat' | 'appearance' }>(), { section: 'appearance' })
const setting = useSettingStore()
const milestone = useMilestoneStore()
const desktop = useDesktopStore()

// ==================== 个性化 ====================
const replyDepth = ref(2)
const mixRate = ref(8)
const selfName = ref('铃')
const userName = ref('主人')

/** 形象人格：立即保存（原来在顶栏的下拉框，挪到这里） */
const PERSONA_OPTIONS = [
  { id: 'daily', label: '日常' },
  { id: 'chuunibyou', label: '中二' },
  { id: 'healing', label: '治愈' },
  { id: 'lewd', label: '涩涩' },
]
async function pickPersona(id: string) {
  try {
    await setting.update({ persona: id })
    await nativePetConfig(setting.nativePetSpeech).catch(() => {})
  } catch (e) {
    toastErr(`切换人格失败：${e}`)
  }
}

const personaBaseline = ref('')
const appearanceBaseline = ref('')
const draftsReady = ref(false)
function personaSnapshot() {
  return JSON.stringify([mixRate.value, selfName.value, userName.value, replyDepth.value])
}
async function savePersona(): Promise<boolean> {
  try {
    await setting.update({
      depth: replyDepth.value,
      language_mix_rate: mixRate.value,
      self_name: selfName.value,
      user_name: userName.value,
    })
    personaBaseline.value = personaSnapshot()
    toastOk('个性化设置已保存')
    return true
  } catch {
    toastErr('个性化设置保存失败，请重试')
    return false
  }
}

// ==================== 桌宠（悬浮球） ====================
async function saveBallSettings() {
  await setting.update({
    floating_ball_mode: setting.floatingBallMode,
    floating_ball_size: setting.floatingBallSize,
    floating_ball_opacity: setting.floatingBallOpacity,
    floating_ball_breathing: setting.floatingBallBreathing,
    floating_ball_flash: setting.floatingBallFlash,
    floating_ball_chatter: setting.floatingBallChatter,
  })
  toastOk('悬浮球设置已保存')
}
/** 开关类改动：先写回 store 再整体保存（顺序固定，避免读到旧值） */
async function setBallFlag(
  key: 'floatingBallEnabled' | 'floatingBallBreathing' | 'floatingBallFlash' | 'floatingBallChatter',
  value: boolean,
) {
  setting[key] = value
  await saveBallSettings()
}
async function resetBallPosition() {
  await setting.update({ floating_ball_position: [0, 0] })
  toastOk('位置已重置（下次启动生效）')
}

// 圆球只有两种样子；Live2D 是另一种「形态」，不在这里选
const BALL_MODES = [
  { id: 'avatar', label: '头像' },
  { id: 'simple', label: '纯文字' },
]
function onBallMode(id: string) {
  setting.floatingBallMode = id as 'avatar' | 'simple' | 'live2d'
  void saveBallSettings()
}
const SIZE_ITEMS = [80, 100, 120, 160, 200].map((n) => ({ id: String(n), label: String(n) }))
function onBallSize(id: string) {
  setting.floatingBallSize = Number(id)
  void saveBallSettings()
}
const OPACITY_ITEMS = [1, 0.8, 0.6, 0.4].map((o) => ({ id: String(o), label: `${o * 100}%` }))
const opacityValue = computed(() => {
  const hit = OPACITY_ITEMS.find((i) => Math.abs(setting.floatingBallOpacity - Number(i.id)) < 0.01)
  return hit ? hit.id : String(setting.floatingBallOpacity)
})
function onBallOpacity(id: string) {
  setting.floatingBallOpacity = Number(id)
  void saveBallSettings()
}

// ==================== 桌面伙伴（原生桌宠） ====================
const nativePet = ref<NativePetStatus | null>(null)
const nativePetMsg = ref('')
const switchingPet = ref(false)
const rendererLabel = computed(() => {
  switch (nativePet.value?.renderer) {
    case 'live2d': return 'Live2D 动态形象'
    case 'frames': return '角色动画帧'
    case 'png': return '静态 PNG 头像'
    default: return '尚未确认'
  }
})

async function refreshNativePet() {
  try {
    nativePet.value = await nativePetStatus()
  } catch {
    nativePet.value = null
  }
}
/** 冒气泡开关：写配置 + 立刻用 UDP 通知桌宠进程（关掉后连点它的本地反应也不说话） */
async function onNativePetSpeech(value: boolean) {
  setting.nativePetSpeech = value
  await setting.update({ native_pet_speech: value }).catch((e) => toastErr(`保存失败：${e}`))
  await nativePetConfig(value).catch(() => { /* 桌宠没起来，忽略 */ })
}

async function restartNativePet() {
  try {
    nativePet.value = await nativePetRestart()
    nativePetMsg.value = nativePet.value?.message ?? ''
  } catch (e) {
    nativePetMsg.value = `重启失败：${e}`
  }
}

// ==================== 桌宠形态（Live2D / 圆球 / 不显示） ====================
type PetStyle = 'live2d' | 'ball' | 'off'
const PET_STYLES = [
  { id: 'live2d', label: '独立桌宠' },
  { id: 'ball', label: '圆球桌宠' },
  { id: 'off', label: '不显示' },
]
/** 当前形态由两个开关推导，保证界面上永远只有一个「选中」 */
const petStyle = computed<PetStyle>(() => {
  if (setting.nativePetEnabled) return 'live2d'
  if (setting.floatingBallEnabled) return 'ball'
  return 'off'
})
/** 切换形态：两个开关互斥写回，再分别启停桌宠进程 / 圆球窗口 */
async function onPetStyle(id: string) {
  if (switchingPet.value) return
  switchingPet.value = true
  const style = id as PetStyle
  const previous = [setting.nativePetEnabled, setting.floatingBallEnabled] as const
  setting.nativePetEnabled = style === 'live2d'
  setting.floatingBallEnabled = style === 'ball'
  try {
    await setting.update({
      native_pet_enabled: setting.nativePetEnabled,
      floating_ball_enabled: setting.floatingBallEnabled,
    })
  } catch (e) {
    ;[setting.nativePetEnabled, setting.floatingBallEnabled] = previous
    switchingPet.value = false
    toastErr(`保存失败：${e}`)
    return
  }
  // 桌宠进程：配置开着就拉起，关着就收掉（同一只不会开出第二份）
  try {
    nativePet.value = await nativePetSync()
    nativePetMsg.value = nativePet.value?.message ?? ''
  } catch (e) {
    nativePetMsg.value = `切换失败：${e}`
    toastErr(nativePetMsg.value)
  }
  // 圆球窗口：只有选「圆球」时才显示
  try {
    await desktop.setFloatingBallVisibility(style === 'ball')
  } catch { /* 悬浮球窗口没建好时忽略 */ }
  switchingPet.value = false
  if (style === 'live2d' && !nativePet.value?.running) {
    toastErr(nativePetMsg.value || '独立桌宠未启动，请检查程序状态')
  } else {
    toastOk(style === 'live2d' ? '已启动独立桌宠' : style === 'ball' ? '已切换到圆球桌宠' : '已隐藏桌宠')
  }
}

// ==================== 外观 ====================
type ThemeKey = 'light' | 'dark' | 'win10' | 'edge' | 'minimal' | 'ios-flat' | 'ios-glass'
const THEME_ITEMS = [
  { id: 'dark', label: '深色' },
  { id: 'light', label: '亮色' },
  { id: 'win10', label: 'Win10' },
  { id: 'edge', label: '微软浏览器' },
  { id: 'minimal', label: '极简文字' },
  { id: 'ios-flat', label: 'iOS 扁平' },
  { id: 'ios-glass', label: 'iOS 毛玻璃' },
]
function onTheme(id: string) {
  void setting.setTheme(id as ThemeKey)
}
// 自定义外观使用独立草稿，应用时才写入配置。
const accentColor = ref('')
const dangerColor = ref('')
const bgColor = ref('')
const bgImage = ref('')
const avatarSuzu = ref('')
const avatarUser = ref('')
const bubbleUserColor = ref('')
const bubbleSuzuColor = ref('')
const uiRadius = ref(12)
function appearanceSnapshot() {
  return JSON.stringify([accentColor.value, dangerColor.value, bgColor.value, bgImage.value,
    avatarSuzu.value, avatarUser.value, bubbleUserColor.value, bubbleSuzuColor.value, uiRadius.value])
}
function syncAppearance() {
  accentColor.value = setting.accentColor ?? ''
  dangerColor.value = setting.dangerColor ?? ''
  bgColor.value = setting.bgColor ?? ''
  bgImage.value = setting.bgImage ?? ''
  avatarSuzu.value = setting.avatarSuzu ?? ''
  avatarUser.value = setting.avatarUser ?? ''
  bubbleUserColor.value = setting.bubbleUserColor ?? ''
  bubbleSuzuColor.value = setting.bubbleSuzuColor ?? ''
  uiRadius.value = setting.uiRadius ?? 12
  appearanceBaseline.value = appearanceSnapshot()
}
const personaDirty = computed(() => draftsReady.value && personaSnapshot() !== personaBaseline.value)
const appearanceDirty = computed(() => draftsReady.value && appearanceSnapshot() !== appearanceBaseline.value)

async function saveUiCustom(): Promise<boolean> {
  try {
    await setting.update({
      accent_color: accentColor.value || null,
      danger_color: dangerColor.value || null,
      bg_color: bgColor.value || null,
      bg_image: bgImage.value || null,
      bubble_user_color: bubbleUserColor.value || null,
      bubble_suzu_color: bubbleSuzuColor.value || null,
      avatar_suzu: avatarSuzu.value || null,
      avatar_user: avatarUser.value || null,
      ui_radius: uiRadius.value,
    })
    appearanceBaseline.value = appearanceSnapshot()
    toastOk('外观自定义已保存')
    milestone.record('first_custom', '第一次自定义外观').catch(() => {})
    return true
  } catch {
    toastErr('外观设置保存失败，请重试')
    return false
  }
}
if (props.section === 'chat') registerSettingsDraft('个性化', { dirty: personaDirty, save: savePersona })
if (props.section === 'appearance') registerSettingsDraft('外观', { dirty: appearanceDirty, save: saveUiCustom })

async function switchPreset(name: string) {
  if (appearanceDirty.value) return
  try {
    await setting.switchThemePreset(name)
    syncAppearance()
  } catch {
    toastErr('主题组合切换失败，请重试')
  }
}

// —— 自定义主题组合 ——
const presetName = ref('')
async function savePreset() {
  const name = presetName.value.trim()
  if (!name) {
    toastErr('请先给这套风格起个名字')
    return
  }
  await setting.saveThemePreset(name)
  toastOk(`已保存主题组合「${name}」，可一键切换`)
  presetName.value = ''
}

// —— 软件内选择图片（背景图 / 头像）——
const bgFileInput = ref<HTMLInputElement | null>(null)
const avatarFileInput = ref<HTMLInputElement | null>(null)
const userAvatarFileInput = ref<HTMLInputElement | null>(null)
function fileToDataUrl(f: File): Promise<string> {
  return new Promise((res, rej) => {
    const r = new FileReader()
    r.onload = () => res(r.result as string)
    r.onerror = () => rej(new Error('读取图片失败'))
    r.readAsDataURL(f)
  })
}
function pickImage(kind: 'bg' | 'avatar' | 'user') {
  const el = kind === 'bg' ? bgFileInput.value : kind === 'avatar' ? avatarFileInput.value : userAvatarFileInput.value
  el?.click()
}
async function onBgFile(e: Event) {
  const input = e.target as HTMLInputElement
  const f = input.files?.[0]
  if (!f) return
  try {
    const path = await saveUiImage(await fileToDataUrl(f), 'bg')
    bgImage.value = path
    toastOk('背景图已选择，点击「应用自定义外观」生效')
  } catch (err) {
    toastErr(`选择失败：${err}`)
  } finally {
    input.value = '' // 重置，允许下次选同一文件也触发
  }
}
async function onAvatarFile(e: Event) {
  const input = e.target as HTMLInputElement
  const f = input.files?.[0]
  if (!f) return
  try {
    const path = await saveUiImage(await fileToDataUrl(f), 'avatar')
    avatarSuzu.value = path
    toastOk('头像已选择，点击「应用自定义外观」生效')
  } catch (err) {
    toastErr(`选择失败：${err}`)
  } finally {
    input.value = ''
  }
}
async function onUserAvatarFile(e: Event) {
  const input = e.target as HTMLInputElement
  const f = input.files?.[0]
  if (!f) return
  try {
    const path = await saveUiImage(await fileToDataUrl(f), 'user')
    avatarUser.value = path
    toastOk('你的头像已选择，点击「应用自定义外观」生效')
  } catch (err) {
    toastErr(`选择失败：${err}`)
  } finally {
    input.value = ''
  }
}

onMounted(async () => {
  await ensureSettingsLoaded()
  if (props.section === 'appearance') {
    void nativePetConfig(setting.nativePetSpeech).catch(() => { /* 忽略 */ })
  }
  replyDepth.value = setting.depth
  mixRate.value = setting.languageMixRate
  selfName.value = setting.selfName
  userName.value = setting.userName
  personaBaseline.value = personaSnapshot()
  syncAppearance()
  draftsReady.value = true
  if (props.section === 'appearance') await refreshNativePet()
})
</script>

<template>
  <div class="page">
    <!-- 个性化 -->
    <AppCard v-if="props.section === 'chat'" title="对话偏好">
      <AppField label="形象人格" hint="决定铃的说话风格，切换立即生效（API 模式下才用得到）。">
        <AppTabs :model-value="setting.persona" :items="PERSONA_OPTIONS" @update:model-value="pickPersona" />
      </AppField>
      <AppField label="回复思考深度" hint="影响思考的深入程度，具体效果取决于模型。">
        <input v-model.number="replyDepth" class="range" type="range" min="1" max="4" step="1" />
        <p class="status-line">当前：{{ ['快速', '平衡', '深入', '认真思考'][replyDepth - 1] }}</p>
      </AppField>
      <AppField label="日语修饰词浓度" hint="0-30；越高铃说话越带日语腔调，0 就是纯中文。">
        <input v-model.number="mixRate" class="range" type="range" min="0" max="30" />
        <p class="status-line">
          当前：{{ mixRate }}（{{ mixRate < 5 ? '低' : mixRate < 15 ? '中' : '高' }}）
        </p>
      </AppField>
      <div class="grid-2">
        <AppField label="自称">
          <AppInput v-model="selfName" placeholder="铃" />
        </AppField>
        <AppField label="对您的称呼">
          <AppInput v-model="userName" placeholder="主人" />
        </AppField>
      </div>
      <div class="row">
        <AppButton variant="primary" @click="savePersona">保存个性化</AppButton>
      </div>
    </AppCard>

    <!-- 桌宠：形态三选一（Live2D 独立小窗 / 应用内圆球 / 不显示） -->
    <AppCard v-if="props.section === 'appearance'" title="桌宠">
      <p class="muted">
        选择独立桌宠或圆球。独立桌宠会根据已安装的素材使用 Live2D、动画帧或静态头像。
      </p>
      <AppField label="形态">
        <AppTabs :items="PET_STYLES" :model-value="petStyle" @update:model-value="onPetStyle" />
      </AppField>
      <p v-if="switchingPet" class="muted" role="status">正在切换桌宠…</p>

      <!-- Live2D 桌宠 -->
      <template v-if="petStyle === 'live2d'">
        <p class="muted">单击互动，长按摸头，拖动调整位置。右键可调整大小和弹跳。开启鼠标穿透后，按 Ctrl+Alt+P 恢复。</p>
        <AppSwitch
          :model-value="setting.nativePetSpeech"
          label="冒气泡"
          hint="聊天回话和点它时都会冒。关掉后两种情况都不冒泡，只保留动作。"
          @update:model-value="onNativePetSpeech"
        />
        <p v-if="nativePet && !nativePet.found" class="muted">
          没找到桌宠程序 pet\pet-native.exe：这份安装包里可能没带上它（开发版常见），用正式安装包装一次就有。
        </p>
        <template v-else>
          <div class="status-line">
            <span>状态</span>
            <AppStatusDot :state="nativePet?.running ? 'ok' : 'idle'" :text="nativePet?.running ? '运行中' : '未运行'" />
            <span v-if="nativePetMsg" class="muted">{{ nativePetMsg }}</span>
          </div>
          <p v-if="nativePet?.running" class="muted">
            当前形象：{{ rendererLabel }}
            <template v-if="nativePet.renderer === 'png'">。动态形象需要对应的运行库和模型素材。</template>
          </p>
          <div class="row">
            <AppButton @click="refreshNativePet">刷新状态</AppButton>
            <AppButton :disabled="!setting.nativePetEnabled" @click="restartNativePet">重启桌宠</AppButton>
          </div>
        </template>
      </template>

      <!-- 圆球桌宠 -->
      <template v-else-if="petStyle === 'ball'">
        <AppField label="样子">
          <AppTabs :items="BALL_MODES" :model-value="setting.floatingBallMode === 'simple' ? 'simple' : 'avatar'" @update:model-value="onBallMode" />
        </AppField>
        <AppField label="大小（像素）">
          <AppTabs :items="SIZE_ITEMS" :model-value="String(setting.floatingBallSize)" @update:model-value="onBallSize" />
        </AppField>
        <AppField label="透明度">
          <AppTabs :items="OPACITY_ITEMS" :model-value="opacityValue" @update:model-value="onBallOpacity" />
        </AppField>
        <AppSwitch
          :model-value="setting.floatingBallBreathing"
          label="呼吸动画"
          @update:model-value="(v) => setBallFlag('floatingBallBreathing', v)"
        />
        <AppSwitch
          :model-value="setting.floatingBallFlash"
          label="消息闪烁"
          @update:model-value="(v) => setBallFlag('floatingBallFlash', v)"
        />
        <AppSwitch
          :model-value="setting.floatingBallChatter"
          label="偶尔自言自语"
          hint="关掉后只有动作，不冒气泡"
          @update:model-value="(v) => setBallFlag('floatingBallChatter', v)"
        />
        <div class="row">
          <AppButton @click="resetBallPosition">重置位置</AppButton>
        </div>
      </template>

      <!-- 都不显示 -->
      <p v-else class="muted">两种形态都不显示；聊天、记忆和桌宠气泡联动都会跟着停。</p>
    </AppCard>

    <details v-if="props.section === 'appearance'" class="custom-options">
      <summary>外部虚拟形象互联（VBIL）</summary>
      <VBILSettings />
    </details>

    <!-- 外观 -->
    <AppCard v-if="props.section === 'appearance'" title="外观">
      <AppField label="界面主题">
        <AppTabs :items="THEME_ITEMS" :model-value="setting.theme" @update:model-value="onTheme" />
      </AppField>

      <div class="divider" />
      <details class="custom-options">
        <summary>自定义颜色、图片与圆角</summary>

      <AppField label="主色" hint="设置主色后，铃的气泡 / 危险按钮自动跟随（可单独覆盖）。">
        <div class="row">
          <AppInput v-model="accentColor" placeholder="点右侧色块选择，或直接填色值" />
          <input v-model="accentColor" class="swatch" type="color" aria-label="选择主色" />
        </div>
      </AppField>
      <AppField label="危险色（删除/错误按钮）" hint="留空则跟随主色。">
        <div class="row">
          <AppInput v-model="dangerColor" placeholder="留空则跟随主色" />
          <input v-model="dangerColor" class="swatch" type="color" aria-label="选择危险色" />
        </div>
      </AppField>
      <AppField label="背景色">
        <div class="row">
          <AppInput v-model="bgColor" placeholder="点右侧色块选择" />
          <input v-model="bgColor" class="swatch" type="color" aria-label="选择背景色" />
        </div>
      </AppField>
      <AppField label="背景图（选填）">
        <div class="row">
          <AppInput v-model="bgImage" placeholder="图片路径，或点「选择图片」从本机挑" />
          <AppButton @click="pickImage('bg')">选择图片</AppButton>
        </div>
        <input ref="bgFileInput" class="hidden-file" type="file" accept="image/*" @change="onBgFile" />
      </AppField>
      <AppField label="铃的头像" hint="可以填 emoji / 文字，也可以选一张图片。">
        <div class="row">
          <AppInput v-model="avatarSuzu" placeholder="铃" />
          <AppButton @click="pickImage('avatar')">选头像图</AppButton>
        </div>
        <input ref="avatarFileInput" class="hidden-file" type="file" accept="image/*" @change="onAvatarFile" />
      </AppField>
      <AppField label="你的头像（选填）" hint="留空则不显示。">
        <div class="row">
          <AppInput v-model="avatarUser" placeholder="（留空则不显示）" />
          <AppButton @click="pickImage('user')">选头像图</AppButton>
        </div>
        <input ref="userAvatarFileInput" class="hidden-file" type="file" accept="image/*" @change="onUserAvatarFile" />
      </AppField>
      <AppField :label="`圆角：${uiRadius ?? 12}px`">
        <input v-model.number="uiRadius" class="range" type="range" min="0" max="24" />
      </AppField>
      <AppField label="你的气泡颜色">
        <div class="row">
          <AppInput v-model="bubbleUserColor" placeholder="点右侧色块选择" />
          <input v-model="bubbleUserColor" class="swatch" type="color" aria-label="选择你的气泡颜色" />
        </div>
      </AppField>
      <AppField label="铃的气泡颜色">
        <div class="row">
          <AppInput v-model="bubbleSuzuColor" placeholder="点右侧色块选择" />
          <input v-model="bubbleSuzuColor" class="swatch" type="color" aria-label="选择铃的气泡颜色" />
        </div>
      </AppField>
      <div class="row">
        <AppButton variant="primary" @click="saveUiCustom">应用自定义外观</AppButton>
      </div>
      </details>

      <div class="divider" />
      <p class="block-title">主题组合</p>
      <AppField label="保存当前这套风格" hint="保存后一键切换你的专属风格，无需复制粘贴。">
        <div class="row">
          <AppInput v-model="presetName" placeholder="给这套风格起个名字" />
          <AppButton variant="primary" :disabled="appearanceDirty" @click="savePreset">保存组合</AppButton>
        </div>
      </AppField>
      <div v-if="setting.uiThemes && setting.uiThemes.length" class="presets">
        <div v-for="t in setting.uiThemes" :key="t.name" class="preset">
          <span class="grow ellipsis">{{ t.name }}</span>
          <AppButton size="sm" :disabled="appearanceDirty" @click="switchPreset(t.name)">切换</AppButton>
          <AppButton size="sm" @click="setting.deleteThemePreset(t.name)">删除</AppButton>
        </div>
      </div>
    </AppCard>
  </div>
</template>

<style scoped>
.custom-options > summary {
  cursor: pointer;
  color: var(--ui-text);
  padding: var(--ui-sp-2) 0;
}
.page {
  display: flex;
  flex-direction: column;
  gap: var(--ui-sp-3);
  padding-bottom: var(--ui-sp-4);
}
.row {
  display: flex;
  align-items: center;
  gap: var(--ui-sp-2);
  min-width: 0;
}
.grid-2 {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: var(--ui-sp-3);
}
.grow {
  flex: 1;
  min-width: 0;
}
.ellipsis {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.muted {
  margin: 0 0 var(--ui-sp-2);
  font-size: var(--ui-fs-12);
  line-height: var(--ui-line);
  color: var(--ui-text-3);
  overflow-wrap: anywhere;
}
.status-line {
  display: flex;
  align-items: center;
  gap: var(--ui-sp-2);
  margin: 0;
  font-size: var(--ui-fs-12);
  line-height: var(--ui-line);
  color: var(--ui-text-2);
}
.block-title {
  margin: var(--ui-sp-2) 0;
  font-size: var(--ui-fs-13);
  font-weight: 600;
  color: var(--ui-text);
}
.divider {
  height: 1px;
  margin: var(--ui-sp-3) 0;
  background: var(--ui-border);
}
.range {
  width: 100%;
  accent-color: var(--ui-accent);
}
.swatch {
  flex: none;
  width: 34px;
  height: var(--ui-ctl-h);
  padding: 0;
  border: 1px solid var(--ui-border-strong);
  border-radius: var(--ui-r-sm);
  background: transparent;
}
.hidden-file {
  display: none;
}
.presets {
  display: flex;
  flex-direction: column;
  gap: var(--ui-sp-1);
  max-height: 200px;
  overflow-y: auto;
}
.preset {
  display: flex;
  align-items: center;
  gap: var(--ui-sp-2);
  padding: var(--ui-sp-1) var(--ui-sp-2);
  border: 1px solid var(--ui-border);
  border-radius: var(--ui-r-sm);
  font-size: var(--ui-fs-12);
  color: var(--ui-text);
}
</style>

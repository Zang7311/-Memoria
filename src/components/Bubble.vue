<!-- 《铃·记忆体》气泡弹窗（AI-6 任务 6）
     独立半透明气泡窗口：监听 monitor-trigger 事件 → 显示铃的回复
     显示时长按字数自动拉长（8~18 秒，鼠标悬停时暂停）；点击 → 恢复主窗口并聚焦 -->
<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { currentMonitor, getCurrentWindow, LogicalPosition, primaryMonitor } from '@tauri-apps/api/window'
import { WebviewWindow } from '@tauri-apps/api/webviewWindow'
import { assetUrl, isImagePath, onMonitorTrigger } from '../utils/tauri'
import { useSettingStore } from '../stores/settingStore'
import suzuAvatar from '../assets/avatar_suzu.png'

const win = getCurrentWindow()
const setting = useSettingStore()
// 铃的头像：图片路径则显示图片，否则用内置猫娘头像
const avatarImg = computed(() => (isImagePath(setting.avatarSuzu) ? assetUrl(setting.avatarSuzu!) : suzuAvatar))

const visible = ref(false)
const message = ref('')
const appName = ref('')
const windowTitle = ref('')

let hideTimer: number | undefined
let unlisten: (() => void) | undefined
let hideDeadline = 0
let remaining: number | null = null

/** 按当前内容长度起一个隐藏定时器 */
function startHideTimer() {
  if (hideTimer) clearTimeout(hideTimer)
  const ms = remaining ?? durationFor(message.value)
  remaining = null
  hideDeadline = Date.now() + ms
  hideTimer = window.setTimeout(() => {
    visible.value = false
    win.hide()
  }, ms)
}

// 鼠标停在气泡上时暂停倒计时，移开后 2 秒再收（方便慢慢读）
function pauseHide() {
  if (!hideTimer) return
  clearTimeout(hideTimer)
  hideTimer = undefined
  remaining = Math.max(2000, hideDeadline - Date.now())
}
function resumeHide() {
  if (visible.value) {
    if (hideTimer) clearTimeout(hideTimer)
    hideTimer = window.setTimeout(() => {
      visible.value = false
      win.hide()
    }, 2000)
  }
}

// 显示时长（毫秒）：基础 8 秒，每多一个字加 70ms，上限 18 秒。
// 之前固定 3 秒，字还没看完就消失了（主人 2026-11-14 反馈）。
function durationFor(text: string): number {
  const ms = 8000 + Array.from(text).length * 70
  return Math.min(18000, Math.max(8000, ms))
}

onMounted(async () => {
  // 定位到屏幕右下角（monitor.size 是物理像素，除以 scaleFactor 换算逻辑坐标）
  try {
    const monitor = (await currentMonitor()) || (await primaryMonitor())
    if (monitor) {
      const scale = monitor.scaleFactor || 1
      const lw = Math.round(monitor.size.width / scale)
      const lh = Math.round(monitor.size.height / scale)
      const w = 420
      const h = 150
      await win.setPosition(
        new LogicalPosition(Math.max(0, lw - w - 24), Math.max(0, lh - h - 24)),
      )
    }
  } catch { /* 忽略 */ }

  unlisten = await onMonitorTrigger((payload) => {
    message.value = payload.reply
    appName.value = payload.app_name
    windowTitle.value = payload.window_title
    visible.value = true
    startHideTimer()
    win.show().catch(() => {})
  })
})

onUnmounted(() => {
  if (hideTimer) clearTimeout(hideTimer)
  unlisten?.()
})

// 点击气泡 → 恢复主窗口并跳转到对话
async function onClickBubble() {
  try {
    const main = await WebviewWindow.getByLabel('main')
    await main?.show()
    await main?.setFocus()
    win.hide()
  } catch { /* 忽略 */ }
}
</script>

<template>
  <div class="bubble-shell" @click="onClickBubble" @mouseenter="pauseHide" @mouseleave="resumeHide">
    <transition name="fade">
      <div v-if="visible" class="bubble-card">
        <div class="bubble-head">
          <span class="avatar">
            <img v-if="avatarImg" :src="avatarImg" class="avatar-img" />
            <template v-else>{{ setting.avatarSuzu || '铃' }}</template>
          </span>
          <span class="from">铃</span>
          <span class="ctx">{{ appName }}<template v-if="windowTitle"> · {{ windowTitle }}</template></span>
        </div>
        <div class="bubble-text">{{ message }}</div>
        <div class="bubble-hint">点击回到主窗口</div>
      </div>
    </transition>
  </div>
</template>

<style scoped>
.bubble-shell {
  width: 100vw;
  height: 100vh;
  display: flex;
  align-items: flex-end;
  justify-content: flex-end;
  user-select: none;
  -webkit-user-select: none;
}
.bubble-card {
  width: 400px;
  border-radius: 16px;
  /* 深色底 + 亮字：之前是浅粉浅蓝底配浅色字，对比度太低看不清（主人 2026-11-14 反馈） */
  background: linear-gradient(135deg, rgba(24, 20, 28, 0.97), rgba(40, 34, 48, 0.97));
  color: #f7f1f5;
  padding: 12px 16px 10px;
  box-shadow: 0 14px 36px rgba(0, 0, 0, 0.55);
  border: 1px solid rgba(255, 255, 255, 0.16);
  cursor: pointer;
  backdrop-filter: blur(6px);
}
.bubble-head {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-bottom: 6px;
}
.avatar {
  width: 22px;
  height: 22px;
  border-radius: 50%;
  background: rgba(255, 255, 255, 0.9);
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: var(--fs-13);
  overflow: hidden;
  flex-shrink: 0;
}
.avatar-img { width: 100%; height: 100%; object-fit: cover; }
.from {
  font-weight: 600;
  font-size: var(--fs-13);
}
.ctx {
  font-size: var(--fs-12, 12px);
  color: rgba(255, 255, 255, 0.72);
  opacity: 1;
  margin-left: auto;
  max-width: 180px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.bubble-text {
  font-size: var(--fs-15, 15px);
  line-height: 1.6;
  word-break: break-word;
  white-space: pre-wrap;
  max-height: 96px;
  overflow: hidden;
}
.bubble-hint {
  margin-top: 8px;
  text-align: right;
  font-size: var(--fs-11, 11px);
  color: rgba(255, 255, 255, 0.66);
}
.fade-enter-active,
.fade-leave-active {
  transition: opacity 0.25s ease, transform 0.25s ease;
}
.fade-enter-from,
.fade-leave-to {
  opacity: 0;
  transform: translateY(10px);
}
</style>

<!-- 气泡窗口必须全透明 -->
<style>
html,
body,
#app,
.app-root {
  background: transparent !important;
}
</style>

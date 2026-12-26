<!-- 《铃·记忆体》设置页外框
     左侧分区导航 + 右侧内容。只保留「标签切换」和跨分页共享状态（配置文件加载、工具箱面板开关），
     各分区的内容都在 src/components/settings/ 下，一页一个组件，样式统一走 design tokens。 -->
<script setup lang="ts">
import { computed, nextTick, onMounted, provide, ref, watch } from 'vue'
import AppButton from '../components/ui/AppButton.vue'
import TheIcon from '../components/TheIcon.vue'
import ToolboxPanel from '../components/ToolboxPanel.vue'
import SettingsSection from '../components/settings/SettingsSection.vue'
import { SETTINGS_TOOLBOX } from '../components/settings/shared'
import { useMilestoneStore } from '../stores/milestoneStore'
import { useSettingStore } from '../stores/settingStore'
import { provideSettingsDrafts } from '../components/settings/drafts'

const NAV = [
  { key: 'general', label: '通用', icon: 'settings' },
  { key: 'model', label: '模型', icon: 'command' },
  { key: 'chat', label: '对话', icon: 'chat' },
  { key: 'appearance', label: '外观与桌宠', icon: 'customize' },
  { key: 'memory', label: '记忆与同步', icon: 'memory' },
  { key: 'security', label: '权限与安全', icon: 'lock' },
  { key: 'tools', label: '插件与工具', icon: 'plugin' },
  { key: 'monitor', label: '屏幕监测', icon: 'monitor' },
  { key: 'about', label: '诊断与关于', icon: 'diagnostic' },
]

const drafts = provideSettingsDrafts()
const dirtyNames = computed(() => [...drafts].filter(([, draft]) => draft.dirty.value).map(([name]) => name))
const closePrompt = ref(false)
const savingDrafts = ref(false)
const saveError = ref('')
let closeResolver: ((value: boolean) => void) | null = null
const dialogElement = ref<HTMLElement | null>(null)
let previousFocus: HTMLElement | null = null
function dialogKeys(event: KeyboardEvent) {
  if (event.key === 'Escape') {
    event.preventDefault()
    event.stopPropagation()
    if (!savingDrafts.value) finishClose(false)
  }
  if (event.key !== 'Tab' || !dialogElement.value) return
  const buttons = Array.from(dialogElement.value.querySelectorAll<HTMLButtonElement>('button:not(:disabled)'))
  if (!buttons.length) {
    event.preventDefault()
    return
  }
  const first = buttons[0]
  const last = buttons[buttons.length - 1]
  if (event.shiftKey && (document.activeElement === first || document.activeElement === dialogElement.value)) {
    event.preventDefault()
    last.focus()
  } else if (!event.shiftKey && document.activeElement === last) {
    event.preventDefault()
    first.focus()
  }
}
async function requestClose(): Promise<boolean> {
  if (savingPage.value || savingDrafts.value || closeResolver) return false
  if (!dirtyNames.value.length) return true
  previousFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null
  saveError.value = ''
  closePrompt.value = true
  void nextTick(() => dialogElement.value?.focus())
  return new Promise(resolve => { closeResolver = resolve })
}
function finishClose(value: boolean) {
  closePrompt.value = false
  closeResolver?.(value)
  closeResolver = null
  const restore = previousFocus
  if (!value) void nextTick(() => restore?.focus())
  previousFocus = null
}
async function saveAndClose() {
  savingDrafts.value = true
  try {
    for (const name of [...dirtyNames.value]) {
      if (!(await drafts.get(name)?.save())) {
        saveError.value = '部分设置保存失败，请继续编辑并检查提示。'
        active.value = name === '网络' ? 'general' : name === '模型' ? 'model' : name === '个性化' ? 'chat' : 'appearance'
        return
      }
    }
    if (dirtyNames.value.length) {
      saveError.value = '仍有未保存的更改，请继续编辑。'
    } else {
      finishClose(true)
    }
  } catch {
    saveError.value = '保存失败，请继续编辑并重试。'
  } finally {
    savingDrafts.value = false
  }
}
const pageDraftNames: Record<string, string[]> = {
  general: ['网络'], model: ['模型'], chat: ['个性化'], appearance: ['外观'],
}
const currentDirty = computed(() => (pageDraftNames[active.value] ?? [])
  .filter(name => drafts.get(name)?.dirty.value))
const barError = ref('')
const savingPage = ref(false)
async function saveCurrent() {
  savingPage.value = true
  barError.value = ''
  try {
    for (const name of [...currentDirty.value]) {
      if (!(await drafts.get(name)?.save())) {
        barError.value = '保存失败，请检查设置后重试。'
        return
      }
    }
  } catch {
    barError.value = '保存失败，请重试。'
  } finally {
    savingPage.value = false
  }
}
defineExpose({ requestClose })

const active = ref('general')
watch(active, () => { barError.value = '' })
function navigate(section: string) {
  if (NAV.some(item => item.key === section)) active.value = section
}
const current = computed(() => NAV.find((item) => item.key === active.value) ?? NAV[0])

// 工具箱面板挂在外框上：切分区时不跟着「通用」卸载，行为与旧版一致
const toolboxOpen = ref(false)
provide(SETTINGS_TOOLBOX, {
  open: toolboxOpen,
  toggle: () => {
    toolboxOpen.value = !toolboxOpen.value
  },
})

const setting = useSettingStore()
const milestone = useMilestoneStore()

onMounted(async () => {
  if (!setting.loaded) await setting.loadConfig()
  // P3：确保陪伴记录已加载（防 App.vue 未加载完成）
  if (!milestone.loaded) await milestone.load()
})
</script>

<template>
  <div class="settings-view">
    <nav class="side" role="tablist" aria-label="设置分区" :inert="closePrompt">
      <button
        v-for="item in NAV"
        :key="item.key"
        type="button"
        role="tab"
        class="side-btn"
        :class="{ on: active === item.key }"
        :aria-selected="active === item.key"
        @click="active = item.key"
      >
        <TheIcon :name="item.icon" :size="15" />
        <span class="side-label">{{ item.label }}</span>
      </button>
    </nav>

    <div class="main" :inert="closePrompt">
      <header class="head">
        <h3 class="head-title">设置</h3>
        <span class="head-sub">{{ current.label }}</span>
      </header>
      <div class="content">
        <KeepAlive include="SettingsSection">
          <SettingsSection :key="current.key" :section="current.key" @navigate="navigate" />
        </KeepAlive>
      </div>
      <footer v-if="currentDirty.length || active === 'model'" class="save-bar">
        <span role="status">{{ barError || (currentDirty.length ? '当前分区有未保存的更改' : '模型设置已保存') }}</span>
        <AppButton variant="primary" :disabled="savingPage || !currentDirty.length" @click="saveCurrent">
          {{ savingPage ? '保存中…' : active === 'model' ? '保存模型设置' : '保存更改' }}
        </AppButton>
      </footer>
    </div>

    <div v-if="closePrompt" class="draft-overlay">
      <section ref="dialogElement" class="draft-dialog" role="dialog" aria-modal="true" aria-labelledby="draft-title" tabindex="-1" @keydown="dialogKeys">
        <h3 id="draft-title">有未保存的更改</h3>
        <p>{{ dirtyNames.join('、') }}设置尚未保存。</p>
        <p v-if="saveError" role="alert">{{ saveError }}</p>
        <div class="draft-actions">
          <AppButton variant="danger" :disabled="savingDrafts" @click="finishClose(true)">放弃更改</AppButton>
          <AppButton :disabled="savingDrafts" @click="finishClose(false)">继续编辑</AppButton>
          <AppButton variant="primary" :disabled="savingDrafts" @click="saveAndClose">{{ savingDrafts ? '保存中…' : '保存并离开' }}</AppButton>
        </div>
      </section>
    </div>
    <ToolboxPanel v-if="toolboxOpen" @close="toolboxOpen = false" />
  </div>
</template>

<style scoped>
.settings-view {
  position: relative;
  display: flex;
  height: 100%;
  min-height: 0;
  background: var(--ui-bg);
  color: var(--ui-text);
}

/* ---------- 左侧分区导航 ---------- */
.side {
  flex: none;
  width: 168px;
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: var(--ui-sp-3) var(--ui-sp-2);
  border-right: 1px solid var(--ui-border);
  overflow-y: auto;
}
.side-btn {
  position: relative;
  display: flex;
  align-items: center;
  gap: var(--ui-sp-2);
  width: 100%;
  height: 34px;
  padding: 0 var(--ui-sp-2);
  border: 0;
  border-radius: var(--ui-r-sm);
  background: transparent;
  color: var(--ui-text-2);
  font-size: var(--ui-fs-13);
  line-height: 1;
  text-align: left;
  transition: background var(--ui-dur-1) var(--ui-ease), color var(--ui-dur-1) var(--ui-ease);
}
.side-btn:hover {
  background: var(--ui-hover);
  color: var(--ui-text);
}
.side-btn.on {
  background: var(--ui-active);
  color: var(--ui-text);
}
.side-btn.on::before {
  content: '';
  position: absolute;
  left: 0;
  width: 2px;
  height: 16px;
  border-radius: var(--ui-r-pill);
  background: var(--ui-accent);
}
.side-label {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* ---------- 右侧内容 ---------- */
.main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
}
.head {
  flex: none;
  display: flex;
  align-items: baseline;
  gap: var(--ui-sp-2);
  min-height: var(--ui-head-h);
  padding: var(--ui-sp-2) var(--ui-sp-5) 0;
  padding-right: calc(var(--ui-sp-6) + var(--ui-sp-5));
  border-bottom: 1px solid var(--ui-border);
}
.head-title {
  margin: 0;
  font-size: var(--ui-fs-16);
  font-weight: 600;
  color: var(--ui-text);
}
.head-sub {
  font-size: var(--ui-fs-12);
  color: var(--ui-text-3);
}
.content {
  flex: 1;
  min-height: 0;
  padding: var(--ui-sp-4) var(--ui-sp-5);
  overflow-y: auto;
  overflow-x: hidden;
}
.save-bar {
  flex: none; display: flex; align-items: center; justify-content: space-between;
  gap: var(--ui-sp-2); padding: var(--ui-sp-2) var(--ui-sp-5);
  border-top: 1px solid var(--ui-border); background: var(--ui-raised);
}
.draft-overlay {
  position: absolute; inset: 0; z-index: 20; display: grid; place-items: center;
  background: color-mix(in srgb, var(--ui-text) 25%, transparent);
}
.draft-dialog {
  background: var(--ui-raised); color: var(--ui-text); padding: var(--ui-sp-4);
  border: 1px solid var(--ui-border); border-radius: var(--ui-r-lg);
  max-width: min(90%, 420px);
}
.draft-actions { display: flex; gap: var(--ui-sp-2); flex-wrap: wrap; }
.draft-dialog:focus { outline: none; }
</style>

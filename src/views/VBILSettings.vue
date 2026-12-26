<!-- 《铃·记忆体》VBIL 虚拟形象互联设置
     总开关 / 响应模式 / 端口显示 / 在线客户端列表 / 白名单 / 扫描形象 -->
<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import AppCard from '../components/ui/AppCard.vue'
import AppButton from '../components/ui/AppButton.vue'
import AppInput from '../components/ui/AppInput.vue'
import AppSwitch from '../components/ui/AppSwitch.vue'
import AppTabs from '../components/ui/AppTabs.vue'
import AppField from '../components/ui/AppField.vue'

interface OnlineClient {
  id: string
  name: string | null
  capabilities: string[]
  connected_at: string
  missed_pongs: number
}

interface VbilStatus {
  enabled: boolean
  mode: string
  port: number
  whitelist: string[]
}

interface SuspectedAvatar {
  hwnd: number
  title: string
  class: string
  process: string
}

const status = ref<VbilStatus>({ enabled: false, mode: 'rule_only', port: 54547, whitelist: [] })
const clients = ref<OnlineClient[]>([])
const suspected = ref<SuspectedAvatar[]>([])
const loading = ref(false)
const scanning = ref(false)
const msg = ref('')
const newWhitelistId = ref('')

async function loadStatus() {
  try {
    status.value = await invoke<VbilStatus>('get_vbil_status')
  } catch (e) {
    msg.value = `加载状态失败：${e}`
  }
}

async function loadClients() {
  try {
    clients.value = await invoke<OnlineClient[]>('get_online_clients')
  } catch (e) {
    msg.value = `加载客户端列表失败：${e}`
  }
}

async function refresh() {
  loading.value = true
  await Promise.all([loadStatus(), loadClients()])
  loading.value = false
}

async function setEnabled(enabled: boolean) {
  try {
    await invoke('set_vbil_enabled', { enabled })
    status.value.enabled = enabled
    msg.value = status.value.enabled ? '已开启虚拟形象互联' : '已关闭虚拟形象互联'
    setTimeout(() => (msg.value = ''), 3000)
  } catch (e) {
    msg.value = String(e)
  }
}

const modeItems = [
  { id: 'off', label: '关闭' },
  { id: 'rule_only', label: '固定回复' },
  { id: 'ai', label: 'AI 对话' },
]
async function onModeChange(mode: string) {
  try {
    await invoke('set_vbil_mode', { mode })
    status.value.mode = mode
  } catch (e) {
    msg.value = String(e)
  }
}

async function doScan() {
  scanning.value = true
  try {
    suspected.value = await invoke<SuspectedAvatar[]>('scan_windows')
    if (suspected.value.length === 0) {
      msg.value = '未发现疑似虚拟形象窗口'
      setTimeout(() => (msg.value = ''), 3000)
    }
  } catch (e) {
    msg.value = `扫描失败：${e}`
  } finally {
    scanning.value = false
  }
}

async function addWhitelist() {
  const id = newWhitelistId.value.trim()
  if (!id) return
  const list = [...status.value.whitelist, id]
  try {
    await invoke('set_whitelist', { ids: list })
    status.value.whitelist = list
    newWhitelistId.value = ''
  } catch (e) {
    msg.value = String(e)
  }
}

async function removeWhitelist(id: string) {
  const list = status.value.whitelist.filter((x) => x !== id)
  try {
    await invoke('set_whitelist', { ids: list })
    status.value.whitelist = list
  } catch (e) {
    msg.value = String(e)
  }
}

onMounted(refresh)
</script>

<template>
  <div class="vbil-settings">
    <AppCard title="虚拟形象互联（VBIL）">
      <AppSwitch :model-value="status.enabled" label="启用互联" @update:model-value="setEnabled" />
      <AppField label="响应模式">
        <AppTabs :items="modeItems" :model-value="status.mode" @update:model-value="onModeChange" />
      </AppField>
      <div class="actions">
        <span>端口　{{ status.port }}</span>
        <AppButton size="sm" :disabled="loading" @click="refresh">刷新</AppButton>
      </div>
      <p v-if="msg" class="message" role="status">{{ msg }}</p>
    </AppCard>
    <AppCard title="发现形象">
      <AppButton :disabled="scanning" @click="doScan">{{ scanning ? '扫描中…' : '扫描窗口' }}</AppButton>
      <div v-if="suspected.length" class="table-wrap">
        <table>
          <thead><tr><th>标题</th><th>进程</th><th>类名</th></tr></thead>
          <tbody>
            <tr v-for="a in suspected" :key="a.hwnd">
              <td>{{ a.title || '（无标题）' }}</td><td><code>{{ a.process }}</code></td><td>{{ a.class }}</td>
            </tr>
          </tbody>
        </table>
      </div>
      <p v-else class="hint">扫描本机正在运行的虚拟形象窗口。</p>
    </AppCard>
    <AppCard title="在线客户端">
      <div v-if="clients.length" class="table-wrap">
        <table>
          <thead><tr><th>编号</th><th>名称</th><th>能力</th><th>连接时间</th></tr></thead>
          <tbody>
            <tr v-for="c in clients" :key="c.id">
              <td><code>{{ c.id }}</code></td><td>{{ c.name || '—' }}</td>
              <td>{{ c.capabilities.join('、') || '—' }}</td><td>{{ c.connected_at }}</td>
            </tr>
          </tbody>
        </table>
      </div>
      <p v-else class="hint">暂无客户端连接</p>
    </AppCard>
    <AppCard title="白名单" hint="留空时允许所有客户端连接">
      <AppField label="客户端编号">
        <div class="actions">
          <AppInput v-model="newWhitelistId" placeholder="输入客户端编号" @keyup.enter="addWhitelist" />
          <AppButton @click="addWhitelist">添加</AppButton>
        </div>
      </AppField>
      <div v-if="status.whitelist.length" class="tags">
        <span v-for="id in status.whitelist" :key="id" class="tag">
          {{ id }} <AppButton size="sm" variant="text" :aria-label="'移除 ' + id" @click="removeWhitelist(id)">移除</AppButton>
        </span>
      </div>
      <p v-else class="hint">尚未设置白名单</p>
    </AppCard>
  </div>
</template>

<style scoped>
.vbil-settings { display: flex; flex-direction: column; gap: var(--ui-sp-3); min-width: 0; }
.actions, .tags, .tag { display: flex; align-items: center; gap: var(--ui-sp-2); flex-wrap: wrap; }
.actions > :first-child { min-width: 0; }
.table-wrap { overflow-x: auto; margin-top: var(--ui-sp-2); }
table { width: 100%; border-collapse: collapse; font-size: var(--ui-fs-13); color: var(--ui-text); }
th, td { text-align: left; padding: var(--ui-sp-2); border-bottom: 1px solid var(--ui-border); }
th, .hint { color: var(--ui-text-2); }
.hint, .message { font-size: var(--ui-fs-12); line-height: var(--ui-line); overflow-wrap: anywhere; }
.message, .tag { background: var(--ui-hover); padding: var(--ui-sp-2); border-radius: var(--ui-r-sm); color: var(--ui-text); }
.tag { padding: var(--ui-sp-1) var(--ui-sp-2); }
</style>

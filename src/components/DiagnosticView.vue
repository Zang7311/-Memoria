<!-- 《铃·记忆体》诊断面板（AI-7 4.3）
     系统信息 + 日志查看器（级别过滤/搜索）+ 一键导出诊断包 -->
<script setup lang="ts">
import { onMounted, ref } from 'vue'
import AppCard from './ui/AppCard.vue'
import AppButton from './ui/AppButton.vue'
import AppInput from './ui/AppInput.vue'
import { confirmDialog } from '../utils/dialog'
import type { LogLevel, SystemInfo } from '../types'
import { clearLogs, exportDiagnostic, getLogs, getSystemInfo } from '../utils/tauri'

const info = ref<SystemInfo | null>(null)
const loadingInfo = ref(false)

const logs = ref<string[]>([])
const total = ref(0)
const levelFilter = ref<LogLevel | undefined>(undefined)
const keyword = ref('')
const logMsg = ref('')

function lineClass(line: string): string {
  const upper = line.toUpperCase()
  if (upper.includes('[ERROR]')) return 'err'
  if (upper.includes('[WARN]')) return 'warn'
  if (upper.includes('[INFO]')) return 'info'
  return ''
}

async function loadInfo() {
  loadingInfo.value = true
  try {
    const res = await getSystemInfo()
    info.value = res.info
  } catch (e) {
    logMsg.value = `系统信息获取失败：${e}`
  } finally {
    loadingInfo.value = false
  }
}

async function loadLogs() {
  try {
    const res = await getLogs({ limit: 300, level: levelFilter.value, keyword: keyword.value || undefined })
    logs.value = res.logs
    total.value = res.total
  } catch (e) {
    logMsg.value = `日志获取失败：${e}`
  }
}

async function doExport() {
  try {
    const res = await exportDiagnostic({ include_logs: true, include_config: true, include_system_info: true })
    logMsg.value = res.success ? `诊断包已导出：${res.file_path}` : `导出失败：${res.error}`
  } catch (e) {
    logMsg.value = `导出失败：${e}`
  }
}

async function doClear() {
  if (!(await confirmDialog('确定清空所有日志吗？此操作无法撤销。', {
    title: '清空日志', confirmText: '清空', danger: true,
  }))) return
  try {
    await clearLogs()
    await loadLogs()
    logMsg.value = '日志已清空'
  } catch (e) {
    logMsg.value = '清空失败：' + String(e)
  }
}

onMounted(() => {
  loadInfo()
  loadLogs()
})
</script>

<template>
  <div class="diag">
    <AppCard title="系统信息">
      <p v-if="loadingInfo" class="hint">加载中…</p>
      <table v-else-if="info" class="info-table">
        <tbody>
          <tr><td>应用版本</td><td>{{ info.app_version }}</td></tr>
          <tr><td>操作系统</td><td>{{ info.os_name }} {{ info.os_version }}</td></tr>
          <tr><td>处理器</td><td>{{ info.cpu_name }}（{{ info.cpu_cores }} 核，使用率 {{ info.cpu_usage.toFixed(1) }}%）</td></tr>
          <tr><td>内存</td><td>{{ (info.memory_used_mb / 1024).toFixed(1) }} / {{ (info.memory_total_mb / 1024).toFixed(1) }} GB</td></tr>
          <tr v-for="d in info.disks" :key="d.name"><td>磁盘 {{ d.name }}</td><td>可用 {{ d.available_gb }} / 共 {{ d.total_gb }} GB</td></tr>
        </tbody>
      </table>
    </AppCard>
    <AppCard :title="'日志查看器（共 ' + total + ' 条）'">
      <div class="log-toolbar">
        <select v-model="levelFilter" aria-label="日志级别" @change="loadLogs">
          <option :value="undefined">全部级别</option>
          <option value="trace">TRACE</option><option value="debug">DEBUG</option>
          <option value="info">INFO</option><option value="warn">WARN</option><option value="error">ERROR</option>
        </select>
        <AppInput v-model="keyword" placeholder="搜索关键词…" aria-label="搜索日志" @keyup.enter="loadLogs" />
        <AppButton @click="loadLogs">搜索</AppButton>
        <AppButton variant="danger" @click="doClear">清空日志</AppButton>
      </div>
      <div class="log-list">
        <p v-if="logs.length === 0" class="hint">暂无日志</p>
        <div v-for="(l, i) in logs" :key="i" class="log-line" :class="lineClass(l)">{{ l }}</div>
      </div>
    </AppCard>
    <AppCard title="导出诊断包" hint="包含脱敏配置、日志和系统信息">
      <AppButton variant="primary" @click="doExport">导出诊断包</AppButton>
      <p class="hint">压缩包保存到数据目录下的 diagnostics 文件夹。</p>
    </AppCard>
    <p v-if="logMsg" class="message" role="status">{{ logMsg }}</p>
  </div>
</template>

<style scoped>
.diag { display: flex; flex-direction: column; gap: var(--ui-sp-3); min-width: 0; }
.hint, .message { font-size: var(--ui-fs-12); color: var(--ui-text-2); line-height: var(--ui-line); overflow-wrap: anywhere; }
.info-table { width: 100%; border-collapse: collapse; font-size: var(--ui-fs-13); color: var(--ui-text); }
.info-table td { padding: var(--ui-sp-1) var(--ui-sp-2); border-bottom: 1px solid var(--ui-border); }
.info-table td:first-child { color: var(--ui-text-2); }
.log-toolbar { display: flex; align-items: center; gap: var(--ui-sp-2); flex-wrap: wrap; margin-bottom: var(--ui-sp-2); }
.log-toolbar :deep(.app-input) { flex: 1; width: auto; min-width: 100px; }
select { height: var(--ui-ctl-h); padding: 0 var(--ui-sp-2); border: 1px solid var(--ui-border-strong);
  border-radius: var(--ui-r-sm); background: var(--ui-raised); color: var(--ui-text); font-size: var(--ui-fs-13); }
.log-list { max-height: 260px; overflow-y: auto; background: var(--ui-bg); border: 1px solid var(--ui-border);
  border-radius: var(--ui-r-sm); padding: var(--ui-sp-2); font-family: var(--font-mono, monospace); font-size: var(--ui-fs-11); }
.log-line { padding: var(--ui-sp-1); white-space: pre-wrap; overflow-wrap: anywhere; color: var(--ui-text-2); }
.log-line.err { color: var(--ui-err); }
.log-line.warn { color: var(--ui-warn); }
.log-line.info { color: var(--ui-accent); }
</style>

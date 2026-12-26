<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import AppButton from '../ui/AppButton.vue'
import AppCard from '../ui/AppCard.vue'
import AppField from '../ui/AppField.vue'
import AppInput from '../ui/AppInput.vue'
import AppSwitch from '../ui/AppSwitch.vue'
import { useSettingStore } from '../../stores/settingStore'
import { networkDiagnostic } from '../../utils/tauri'
import { ensureSettingsLoaded } from './shared'
import { registerSettingsDraft } from './drafts'

const setting = useSettingStore()
const enabled = ref(false)
const url = ref('')
const ready = ref(false)
const busy = ref(false)
const message = ref('')
const dirty = computed(() => ready.value &&
  (enabled.value !== setting.proxyEnabled || url.value.trim() !== (setting.proxyUrl ?? '')))

onMounted(async () => {
  await ensureSettingsLoaded()
  enabled.value = setting.proxyEnabled
  url.value = setting.proxyUrl ?? ''
  ready.value = true
})

function validProxy(address: string): boolean {
  try {
    const parsed = new URL(address)
    return ['http:', 'https:'].includes(parsed.protocol) && !!parsed.hostname &&
      parsed.pathname === '/' && !parsed.search && !parsed.hash
  } catch {
    return false
  }
}

async function save(): Promise<boolean> {
  const address = url.value.trim()
  if (enabled.value && !validProxy(address)) {
    message.value = '请填写有效的 HTTP 或 HTTPS 代理地址，例如 http://127.0.0.1:7890'
    return false
  }
  busy.value = true
  try {
    await setting.update({ proxy_enabled: enabled.value, proxy_url: address || null })
    url.value = address
    message.value = '网络设置已保存'
    return true
  } catch {
    message.value = '网络设置保存失败，请重试'
    return false
  } finally {
    busy.value = false
  }
}

registerSettingsDraft('网络', { dirty, save })

async function diagnose() {
  if (enabled.value && !validProxy(url.value.trim())) {
    message.value = '请填写有效的 HTTP 或 HTTPS 代理地址。'
    return
  }
  busy.value = true
  message.value = '正在诊断网络…'
  try {
    message.value = await networkDiagnostic(enabled.value, url.value.trim() || null)
  } catch {
    message.value = '网络诊断失败，请检查网络设置后重试'
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <AppCard title="网络与代理">
    <fieldset :disabled="busy || !ready" class="network-fields">
      <AppSwitch v-model="enabled" label="使用代理" hint="默认直连。使用本地代理时，请填写代理软件提供的地址。" />
      <AppField label="代理地址" hint="例如 http://127.0.0.1:7890，以代理软件的实际端口为准。">
        <AppInput v-model="url" :disabled="!enabled" placeholder="http://127.0.0.1:7890" autocomplete="off" />
      </AppField>
      <div class="network-actions">
        <AppButton variant="primary" :disabled="!dirty" @click="save">保存网络设置</AppButton>
        <AppButton @click="diagnose">网络诊断</AppButton>
      </div>
    </fieldset>
    <p v-if="message" class="network-message" role="status">{{ message }}</p>
  </AppCard>
</template>

<style scoped>
.network-fields { border: 0; margin: 0; padding: 0; min-width: 0; }
.network-actions { display: flex; gap: var(--ui-sp-2); flex-wrap: wrap; }
.network-message { white-space: pre-wrap; overflow-wrap: anywhere; color: var(--ui-text-2); }
</style>

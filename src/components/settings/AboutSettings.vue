<script setup lang="ts">
import { ref } from 'vue'
import AppCard from '../ui/AppCard.vue'
import AppButton from '../ui/AppButton.vue'
import { checkUpdate } from '../../utils/tauri'

const result = ref('')
const checking = ref(false)
async function check() {
  checking.value = true
  result.value = '检查中…'
  try {
    const response = await checkUpdate(true)
    if (response.error) {
      result.value = '检查失败，请检查网络后重试。'
    } else if (response.has_update && response.version_info) {
      const v = response.version_info
      result.value = '发现新版本 ' + v.latest_version + '（当前 ' + v.current_version + '）'
      if (v.release_notes) result.value += '\n更新内容：' + v.release_notes.slice(0, 200)
      result.value += '\n下载：' + v.release_url
    } else {
      result.value = '当前已是最新版本'
    }
  } catch {
    result.value = '检查失败，请检查网络后重试。'
  } finally {
    checking.value = false
  }
}
</script>

<template>
  <AppCard title="版本更新">
    <AppButton :disabled="checking" @click="check">检查更新</AppButton>
    <p v-if="result" role="status" class="result">{{ result }}</p>
  </AppCard>
</template>

<style scoped>
.result { white-space: pre-wrap; overflow-wrap: anywhere; color: var(--ui-text-2); }
</style>

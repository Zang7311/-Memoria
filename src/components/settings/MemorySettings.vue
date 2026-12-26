<script setup lang="ts">
import { useSettingStore } from '../../stores/settingStore'
import AppButton from '../ui/AppButton.vue'
import AppCard from '../ui/AppCard.vue'

const setting = useSettingStore()
const emit = defineEmits<{ 'open-general': [] }>()
</script>

<template>
  <AppCard title="记忆存储">
    <p class="path">存储位置　{{ setting.dataPath || '默认文档目录 / 铃记忆体' }}</p>
    <p class="hint">修改路径和备份完整配置请前往「通用」。记忆集管理请使用主界面的「记忆」面板。</p>
    <AppButton @click="emit('open-general')">前往通用设置</AppButton>
  </AppCard>
</template>

<style scoped>
.path, .hint { overflow-wrap: anywhere; }
.hint { color: var(--ui-text-3); font-size: var(--ui-fs-12); }
</style>

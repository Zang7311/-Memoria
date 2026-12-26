<script setup lang="ts">
import { ref } from 'vue'
import AppTabs from '../ui/AppTabs.vue'
import GeneralSettings from './GeneralSettings.vue'
import ModelSettings from './ModelSettings.vue'
import PersonaSettings from './PersonaSettings.vue'
import MemorySettings from './MemorySettings.vue'
import LocalAiSettings from './LocalAiSettings.vue'
import VaultSettings from './VaultSettings.vue'
import AboutSettings from './AboutSettings.vue'
import SponsorSettings from './SponsorSettings.vue'
import SyncPanel from '../SyncPanel.vue'
import PluginManager from '../PluginManager.vue'
import QuickCommandPanel from '../QuickCommandPanel.vue'
import MonitorSettings from '../MonitorSettings.vue'
import DiagnosticView from '../DiagnosticView.vue'

const props = defineProps<{ section: string }>()
const emit = defineEmits<{ navigate: [section: string] }>()
const subpage = ref('settings')
const toolPage = ref('plugins')
const syncVisited = ref(false)
const commandsVisited = ref(false)
const toolboxVisited = ref(false)
function selectMemory(id: string) {
  subpage.value = id
  if (id === 'sync') syncVisited.value = true
}
function selectTool(id: string) {
  toolPage.value = id
  if (id === 'commands') commandsVisited.value = true
  if (id === 'toolbox') toolboxVisited.value = true
}
</script>

<template>
  <div class="section">
    <GeneralSettings v-if="props.section === 'general'" section="general" />
    <template v-else-if="props.section === 'model'">
      <ModelSettings />
      <GeneralSettings section="model" />
      <LocalAiSettings section="chat" />
    </template>
    <PersonaSettings v-else-if="props.section === 'chat'" section="chat" />
    <PersonaSettings v-else-if="props.section === 'appearance'" section="appearance" />
    <template v-else-if="props.section === 'memory'">
      <AppTabs :items="[{ id: 'settings', label: '记忆设置' }, { id: 'sync', label: '设备同步' }]"
        :model-value="subpage" @update:model-value="selectMemory" />
      <div v-show="subpage === 'settings'" class="section">
        <GeneralSettings section="memory" />
        <MemorySettings @open-general="emit('navigate', 'general')" />
        <LocalAiSettings section="memory" />
      </div>
      <div v-if="syncVisited" v-show="subpage === 'sync'">
        <SyncPanel @open-security="emit('navigate', 'security')" />
      </div>
    </template>
    <template v-else-if="props.section === 'security'">
      <VaultSettings />
      <GeneralSettings section="security" />
    </template>
    <template v-else-if="props.section === 'tools'">
      <AppTabs :items="[{ id: 'plugins', label: '插件' }, { id: 'commands', label: '快捷指令' }, { id: 'toolbox', label: '工具箱' }]"
        :model-value="toolPage" @update:model-value="selectTool" />
      <div v-show="toolPage === 'plugins'"><PluginManager /></div>
      <div v-if="commandsVisited" v-show="toolPage === 'commands'"><QuickCommandPanel /></div>
      <div v-if="toolboxVisited" v-show="toolPage === 'toolbox'"><GeneralSettings section="tools" /></div>
    </template>
    <MonitorSettings v-else-if="props.section === 'monitor'" />
    <template v-else-if="props.section === 'about'">
      <AboutSettings />
      <DiagnosticView />
      <SponsorSettings />
    </template>
  </div>
</template>

<style scoped>
.section { display: flex; flex-direction: column; gap: var(--ui-sp-3); min-width: 0; }
</style>

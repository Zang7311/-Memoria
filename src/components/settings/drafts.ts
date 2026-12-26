import { inject, onUnmounted, provide, shallowReactive, type ComputedRef, type InjectionKey } from 'vue'

interface Draft {
  dirty: ComputedRef<boolean>
  save: () => Promise<boolean>
}

type Drafts = Map<string, Draft>
const key: InjectionKey<Drafts> = Symbol('settings-drafts')

export function provideSettingsDrafts(): Drafts {
  const drafts = shallowReactive(new Map<string, Draft>())
  provide(key, drafts)
  return drafts
}

export function registerSettingsDraft(name: string, draft: Draft) {
  const drafts = inject(key, null)
  if (!drafts) return
  drafts.set(name, draft)
  onUnmounted(() => drafts.delete(name))
}

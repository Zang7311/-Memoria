// 桌宠（悬浮球）行为内核：台词池与随机节奏。
// 抽成纯函数，组件只负责窗口与动画，行为规则在这里单测。

/** 各类台词池（铃的人设：猫娘、叫主人、少量日语腔） */
export const PET_LINES = {
  poke: ['欸？', '在呢在呢～', '别戳啦，痒…', '有什么事吗？', '主人叫我？'],
  pat: ['唔…好舒服', '再摸一下嘛', '呼噜呼噜…', '今天也很温柔呢', '嘿嘿…'],
  wake: ['唔…醒了', '主人回来啦？', '刚刚打了个盹…'],
  sleep: ['有点困了…', '先眯一会儿…', 'zzz…'],
  drag: ['哇啊——', '放我下来啦～', '要掉下去了！', '轻一点呀…'],
  drop: ['安全着陆…', '哎哟…', '站稳啦'],
  chatter: [
    '今天过得怎么样？',
    '要不要休息一下呀',
    '记得喝水哦',
    '我在等你说话呢',
    '外面天气好吗？',
    '主人～在忙什么？',
  ],
  /** 深夜专用：只在 23:00~05:00 自言自语时使用 */
  night: ['这么晚了还不睡吗…', '熬夜对身体不好哦', '要不要早点休息呀', '我陪你，但别太晚…'],
} as const

export type PetLineKind = keyof typeof PET_LINES

const PERSONA_LINES: Record<string, Partial<Record<PetLineKind, readonly string[]>>> = {
  chuunibyou: {
    poke: ['被选中的人，找本座有事吗？', '这股魔力，是你吗？'],
    pat: ['哼，这份魔力还不错。', '本座认可你的手法。'],
    sleep: ['力量暂时耗尽，容我休息片刻。'],
  },
  healing: {
    poke: ['我在呢，慢慢说。', '今天还好吗？'],
    pat: ['好温柔呀，谢谢你。', '安心多了呢。'],
    sleep: ['有一点困了，先休息一下。'],
  },
  lewd: {
    poke: ['嘿嘿，想找我玩吗？', '我在这儿呀。'],
    pat: ['再摸一下嘛，嘿嘿。'],
    sleep: ['困啦，我先眯一会儿。'],
  },
}

/** 从对应池里随机取一句；random 可注入便于测试 */
export function pickPetLine(kind: PetLineKind, random: () => number = Math.random, persona = 'daily'): string {
  const pool = PERSONA_LINES[persona]?.[kind] ?? PET_LINES[kind]
  if (!pool.length) return ''
  const index = Math.min(pool.length - 1, Math.floor(random() * pool.length))
  return pool[index]
}

/** 是否深夜（23 点之后到早上 5 点之前）；hour 用 0~23，便于测试 */
export function isLateNight(hour: number): boolean {
  return hour >= 23 || hour < 5
}

/** 自言自语时按时间挑台词池：深夜说贴心话，白天说日常话 */
export function pickChatterLine(hour: number, random: () => number = Math.random, persona = 'daily'): string {
  return pickPetLine(isLateNight(hour) ? 'night' : 'chatter', random, persona)
}

/** 待机小动作间隔：18~45 秒 */
export function nextIdleDelay(random: () => number = Math.random): number {
  return 18_000 + Math.floor(random() * 27_000)
}

/** 自言自语间隔：45~120 秒 */
export function nextChatterDelay(random: () => number = Math.random): number {
  return 45_000 + Math.floor(random() * 75_000)
}

/** 多久没互动就趴下打瞌睡：5 分钟 */
export const SLEEP_AFTER_MS = 5 * 60_000

/** 台词气泡显示时长 */
export const BUBBLE_MS = 4200

/** 掉落目标 y：窗口底边贴屏幕底（留一点缝） */
export function fallTargetY(screenHeight: number, winHeight: number, gap = 4): number {
  return Math.max(0, screenHeight - winHeight - gap)
}

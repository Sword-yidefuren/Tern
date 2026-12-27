import { computed, ref } from 'vue'
import { priority } from './focus'
import { invoke } from '@tauri-apps/api/core'
import { isPermissionGranted, requestPermission, sendNotification } from '@tauri-apps/plugin-notification'
import { native, errorText, now } from './desktop'
import {
  asStories,
  chooseInputs,
  defaults,
  dayInChina,
  due,
  newEvidence,
  validate,
  type Plan,
  type BriefResult,
  type Usage,
} from './brief'
import type { Story } from './news'

type Edition = Pick<BriefResult, 'events' | 'warning'> & { created: number; topics: string[] }
function load<T>(key: string, fallback: T): T {
  try {
    return JSON.parse(localStorage.getItem('tern-ds-' + key) ?? 'null') ?? fallback
  } catch {
    return fallback
  }
}
function save(key: string, data: unknown) {
  localStorage.setItem('tern-ds-' + key, JSON.stringify(data))
}
export function useBrief(raw: () => Story[], toast: (t: string) => void) {
  const configured = ref(false),
    busy = ref(false),
    error = ref(''),
    usage = ref<Usage>(),
    ready = ref(false)
  const plan = ref<Plan>(load('plan', defaults))
  if (
    !Array.isArray(plan.value.topics) ||
    plan.value.topics.some((t) => typeof t !== 'string') ||
    validate(plan.value) ||
    typeof plan.value.auto !== 'boolean' ||
    typeof plan.value.notify !== 'boolean'
  )
    plan.value = defaults
  const edition = ref<Edition | null>(load('edition', null))
  if (!Array.isArray(edition.value?.events) || !Number.isFinite(edition.value?.created)) edition.value = null
  const stories = computed(() =>
    edition.value ? asStories(edition.value.events, edition.value.created) : [],
  )
  const fresh = computed(
    () =>
      !!edition.value &&
      dayInChina(edition.value.created) === dayInChina(now.value * 1000) &&
      JSON.stringify(plan.value.topics) === JSON.stringify(edition.value.topics),
  )
  const stamp = computed(() =>
    edition.value
      ? new Date(edition.value.created).toLocaleString('zh-CN', {
          month: 'numeric',
          day: 'numeric',
          hour: '2-digit',
          minute: '2-digit',
          hour12: false,
        })
      : '',
  )
  const last = ref(load('last', ''))
  async function readUsage() {
    try {
      usage.value = await invoke<Usage>('ds_usage')
    } catch {
      usage.value = undefined
    }
  }
  async function init() {
    if (!native) return
    try {
      configured.value = (await invoke<boolean>('ds_configured')) === true
      await readUsage()
      ready.value = true
    } catch (e) {
      error.value = errorText(e)
    }
  }
  async function update(next: Plan, key: string, remove = false) {
    if (busy.value) return false
    if (!native) {
      error.value = '请在 Windows 客户端配置'
      return false
    }
    error.value = remove ? '' : validate(next)
    if (error.value) return false
    busy.value = true
    try {
      if (remove) {
        await invoke('ds_delete_key')
        configured.value = false
        next = { ...plan.value, auto: false, notify: false }
      } else if (key) {
        await invoke('ds_save_key', { key })
        configured.value = true
      }
      if (next.auto && !configured.value) throw '请先配置 DeepSeek API Key。'
      save('plan', next)
      plan.value = next
      ready.value = true
      toast(remove ? '已移除密钥，自动生成已关闭' : '设置已保存')
      return true
    } catch (e) {
      error.value = errorText(e)
      return false
    } finally {
      busy.value = false
    }
  }
  async function track(result: BriefResult, automatic: boolean) {
    const prev = load<string[]>('evidence', [])
    const changes = newEvidence(result.events, prev)
    changes.fresh = changes.fresh.filter((event) => priority(event, Date.now()) > 0)
    save('evidence', changes.known)
    if (
      !automatic ||
      !plan.value.notify ||
      !plan.value.topics.length ||
      !prev.length ||
      !changes.fresh.length
    )
      return
    if (!(await isPermissionGranted()) && (await requestPermission()) !== 'granted') return
    sendNotification({ title: 'Tern · 关注线索待核实', body: changes.fresh[0].title })
  }
  async function run(automatic = false) {
    if (busy.value || !configured.value) return
    const at = Date.now(),
      { topics, budget } = plan.value
    if (automatic && !due(at, last.value, plan.value)) return
    const items = chooseInputs(raw(), topics, at)
    if (!topics.length && !items.length) {
      error.value = '暂无近期公开信息可分析，请先刷新 AI 情报或添加搜索主题。'
      return
    }
    busy.value = true
    error.value = ''
    try {
      // Reserve the day before a billable operation, even if the app is closed midway.
      last.value = dayInChina(at)
      save('last', last.value)
      const result = await invoke<BriefResult>('ds_brief', { items, topics: [...topics], budget })
      usage.value = result.usage
      if (!result.events.length) throw result.warning || '未获得可核对来源的事件，保留上期内容。'
      const next = {
        created: Date.now(),
        events: result.events,
        warning: result.warning,
        topics: [...topics],
      }
      save('edition', next)
      edition.value = next
      await track(result, automatic).catch(() => toast('晨报已更新，提醒未发送'))
      if (!automatic) toast(`已整理 ${result.events.length} 件事`)
    } catch (e) {
      error.value = errorText(e)
      await readUsage()
    } finally {
      busy.value = false
    }
  }
  async function tick() {
    if (!ready.value || !configured.value || busy.value) return
    if (due(Date.now(), last.value, plan.value)) await run(true)
  }
  return {
    configured,
    plan,
    edition,
    stories,
    usage,
    stamp,
    busy,
    error,
    ready,
    fresh,
    last,
    init,
    run,
    update,
    tick,
  }
}
export type BriefController = import('vue').UnwrapNestedRefs<ReturnType<typeof useBrief>>

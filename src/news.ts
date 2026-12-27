import { computed, ref, watch, type Ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { isPermissionGranted, requestPermission, sendNotification } from '@tauri-apps/plugin-notification'
import { listen } from '@tauri-apps/api/event'
import { todaysVideos, videoStories, videoTime, withVideos, type Subscriptions, type VideoPost } from './bili'
import { stories } from './catalog'
import { native, errorText, now } from './desktop'
import { mergeBrief, type Evidence } from './brief'
import { focusToday, priority, sourceTime } from './focus'
import { useBrief } from './useBrief'

export type NewsItem = {
  title: string
  source: string
  category: string
  kind: 'official' | 'community' | 'edition' | 'brief'
  date: string
  summary: string
  plain: string
  impact: string
  url: string
}
export type Story = NewsItem & { id: string; videos?: VideoPost[]; sources?: Evidence[]; score?: number }
const editions: Story[] = stories.map(([title, source, category, date, plain, summary, impact, url], i) => ({
  id: `a${i}`,
  title,
  source,
  category,
  date,
  plain,
  summary,
  impact,
  url,
  kind: 'edition',
}))
function timestamp(item: NewsItem) {
  return Date.parse(item.date.replace(/^(\d{4})\.(\d{2})\.(\d{2})$/, '$1-$2-$3')) || 0
}
export function byline(item: Story) {
  if (item.videos?.length) {
    const v = item.videos[0]
    const source = item.videos.length > 1 ? [...new Set(item.videos.map(p=>p.source.split(' · ')[0]))].join('、') : v.source
    return `${source} · ${videoTime(v.published)} · 待核实`
  }
  if (item.sources) {
    const label = item.sources.some((s) => s.kind === 'official') ? '含官方来源' : '线索待确认'
    const ms = sourceTime(item)
    const date = ms ? new Date(ms).toLocaleDateString('zh-CN', { timeZone: 'Asia/Shanghai' }) : '日期未知'
    return `${item.sources.length > 1 ? '最新来源 ' : ''}${date} · ${label} · ${item.sources.length} 条来源`
  }
  if (item.kind === 'community') return `${item.source} · 社区线索 · 待确认`
  if (item.kind === 'edition') return `${item.source} · 内置选读 · ${item.date}`
  const time = timestamp(item)
  return `${item.source} · 官方说明${time ? ' · ' + new Date(time).toLocaleDateString('zh-CN') : ''}`
}
export function useNews(push: Ref<boolean>, uploads:Ref<boolean>, seen: Ref<string[]>, toast: (msg: string) => void) {
  const live = ref<Story[]>([]),
    busy = ref(false),
    failure = ref(''),
    checked = ref('')
  const brief = useBrief(() => live.value, toast)
  // Keep public subscriptions out of the input to the paid brief.
  const subscription = ref<Subscriptions>({ feeds: [], videos: [], warning: '', last_alert: 0 })
  const subscriptionError = ref('')
  async function sync(refresh = false) {
    try {
      subscription.value = await invoke<Subscriptions>('bili_sync', { notify: push.value, uploads:uploads.value, refresh })
      subscriptionError.value = ''
    } catch (e) { subscriptionError.value = errorText(e) }
  }
  async function subscribe() {
    watch([push,uploads], () => void sync())
    try {
      await listen<Subscriptions>('bili-updated', ({payload}) => { subscription.value = payload })
    } catch {
      window.setInterval(() => void sync(),60000)
    }
    window.addEventListener('focus', () => void sync())
    await sync()
  }
  const videos = computed(() => videoStories(subscription.value.videos))
  const today = computed(() => todaysVideos(videos.value, now.value))
  const combined = computed(() => withVideos(live.value,videos.value))
  const all = computed(() =>
    brief.fresh.value
      ? mergeBrief(brief.stories.value, [...combined.value, ...editions])
      : [...combined.value, ...brief.stories.value, ...editions],
  )
  const front = computed(() => {
    const items = brief.fresh.value ? mergeBrief(brief.stories.value, combined.value) : combined.value
    return focusToday(items.filter(i=>!i.videos), now.value * 1000)
  })
  const status = computed(() => {
    if (brief.busy.value) return '正在处理智能晨报…'
    if (busy.value) return '正在检查公开来源…'
    if (failure.value) return subscription.value.videos.length ? '官方源不可用 · 可查看 B 站订阅' : '官方源不可用 · 可查看已有内容'
    if (brief.error.value) return '智能晨报未更新 · 查看已有内容'
    const result = today.value.length ? 'B 站今日 ' + today.value.length + ' 条' : front.value.length ? `${front.value.length} 条值得留意` : '暂无需要特别留意的消息'
    if (brief.fresh.value) return `${brief.stamp.value} · ${result}`
    return checked.value ? `${checked.value} 检查 · ${result}` : '等待公开来源更新'
  })
  // Keep the first successful poll quiet, even after an offline launch.
  let established = false
  async function announce(items: Story[]) {
    const previous = new Set(seen.value)
    const updates = items.filter((i) => !previous.has(i.id) && priority(i, Date.now()) === 3)
    seen.value = [...new Set([...seen.value, ...items.map((i) => i.id)])].slice(-240)
    const notify = established && push.value && updates.length > 0
    established = true
    if (!notify) return
    if (!(await isPermissionGranted()) && (await requestPermission()) !== 'granted') return
    const extra = updates.length > 1 ? `，还有 ${updates.length - 1} 条相关消息` : ''
    sendNotification({
      title: 'Tern · 额度更新线索',
      body: `${updates[0].title}${extra}\n${updates[0].plain}`,
    })
  }
  async function check(manual = false) {
    if (native && manual) void sync(true)
    if (!native || busy.value) return
    busy.value = true
    try {
      const data = await invoke<NewsItem[]>('fetch_news')
      const unique = new Map(data.map((item) => [`${item.url}|${item.title}`, item]))
      const items = Array.from(unique, ([id, item]) => ({ ...item, id })).sort(
        (a, b) => timestamp(b) - timestamp(a),
      )
      if (!items.some((i) => i.kind === 'official')) {
        if (!live.value.length) live.value = items
        throw '暂时没有收到官方更新，请稍后重试。'
      }
      live.value = items
      checked.value = new Date().toTimeString().slice(0, 5)
      failure.value = ''
      if (manual) toast(`已读取 ${items.length} 条情报`)
      await announce(items).catch(() => toast('消息已更新，系统通知未发送'))
    } catch (e) {
      failure.value = errorText(e)
      if (manual) toast(failure.value)
    } finally {
      busy.value = false
    }
  }
  return { today, subscription, subscriptionError, subscribe, all, front, status, busy, failure, check, brief, live }
}

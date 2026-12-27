import type { Story } from './news'

export type VideoPost = {
  bv: string
  title: string
  published: number
  duration?: number
  source: string
  reset: { product: string; key: string; target: number } | null
}
export type Subscriptions = {
  feeds: { label: string; minutes: number; checked: number; error: string; busy: boolean; due: number }[]
  videos: VideoPost[]
  warning: string
  last_alert: number
}
export const videoUrl = (bv: string, start?: number) =>
  'https://www.bilibili.com/video/' + bv + '/' + (start === undefined ? '' : '?t=' + start)
export function videoDuration(seconds: number) {
  const pad = (n: number) => String(n).padStart(2, '0')
  return (
    (seconds >= 3600 ? Math.floor(seconds / 3600) + ':' : '') +
    pad(Math.floor(seconds / 60) % 60) +
    ':' +
    pad(seconds % 60)
  )
}
const beijing = new Intl.DateTimeFormat('zh-CN', {
  timeZone: 'Asia/Shanghai',
  month: 'numeric',
  day: 'numeric',
  hour: '2-digit',
  minute: '2-digit',
  hourCycle: 'h23',
})
export const videoTime = (seconds: number) => beijing.format(seconds * 1000)

export type VideoStory = Story & { videos: VideoPost[] }
export function todaysVideos(items: VideoStory[], now: number) {
  const day = (t: number) => Math.floor((t + 28800) / 86400)
  return items.filter((i) => day(i.videos[0].published) === day(now))
}
export function videoStories(posts: VideoPost[]): VideoStory[] {
  const unique = new Map<string, VideoPost>()
  for (const post of [...posts].sort((a, b) => b.published - a.published)) {
    if (!unique.has(post.bv)) unique.set(post.bv, post)
  }
  return Array.from(unique.values(), (post) => {
    const { title, published, source, reset, bv } = post
    return {
      id: 'bili:' + bv,
      videos: [post],
      kind: 'community',
      category: 'B 站订阅',
      title,
      date: new Date(published * 1000).toISOString(),
      source,
      url: videoUrl(bv),
      summary: '',
      plain: reset
        ? 'UP 主标题提到了 ' + reset.product + ' 额度变化。适用范围和生效时间待核实。'
        : '来自 B 站公开合集，可打开原视频查看详情。',
      impact: reset
        ? '请查看自己的用量页面和官方公告，再安排开发任务。'
        : '可打开原视频查看细节，具体版本和开放范围以官方说明为准。',
    }
  })
}

// Retire the historical hand-picked link from the list while the same BV is in a subscription.
export function withVideos(items: Story[], videos: Story[]) {
  if (!videos.length) return items
  const ids = new Set(videos.flatMap((i) => i.videos?.map((v) => v.bv) ?? []))
  const other = items.filter(
    (i) => i.kind !== 'community' || !ids.has(i.url.match(/\/video\/(BV\w{10})/)?.[1] ?? ''),
  )
  return [...videos, ...other].sort((a, b) => (Date.parse(b.date) || 0) - (Date.parse(a.date) || 0))
}

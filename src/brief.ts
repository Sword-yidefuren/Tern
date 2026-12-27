import type { Story } from './news'

export type Evidence = {
  title: string
  source: string
  kind: 'official' | 'community' | 'search'
  url: string
  summary: string
  date: string
}
export type BriefEvent = {
  title: string
  summary: string
  impact: string
  score: number
  sources: Evidence[]
}
export type Usage = { month: string; spent: number; searches: number; analyses: number; cached?: [string,number,Evidence[]][] }
export type BriefResult = { events: BriefEvent[]; warning: string; usage: Usage }
export type Plan = { topics: string[]; budget: number; auto: boolean; notify: boolean }
export const defaults: Plan = {
  topics: ['Codex 额度重置 订阅政策', 'Antigravity Gemini 更新'],
  budget: 10,
  auto: false,
  notify: false,
}
export const dayInChina = (at: number) => new Date(at + 8 * 3600000).toISOString().slice(0, 10)
export function due(at: number, last: string, plan: Plan) {
  const shifted = new Date(at + 8 * 3600000)
  return plan.auto && dayInChina(at) > last && shifted.getUTCHours() * 60 + shifted.getUTCMinutes() >= 510
}
export function validate(plan: Plan) {
  if (!Number.isInteger(plan.budget) || plan.budget < 1 || plan.budget > 100)
    return '月预算请填 1～100 的整数。'
  if (plan.topics.length > 3 || plan.topics.some((t) => !t.trim() || [...t].length > 80))
    return '最多 3 个主题，每个不超过 80 字。'
  if (plan.topics.some((t) => /sk-[\w-]{12,}|\.sztu\.edu\.cn|[A-Z]:[\\/]/i.test(t)))
    return '请移除疑似密钥、校园链接或本机路径。'
  return ''
}
export function evidenceKey(item: Pick<Evidence, 'title' | 'url'>) {
  return item.url + '|' + item.title
}
export function chooseInputs(items: Story[], topics: string[], now: number): Evidence[] {
  const words = [
    ...new Set(
      topics
        .join(' ')
        .toLowerCase()
        .match(/[a-z0-9+.-]{2,}|[\u4e00-\u9fff]{2,}/g) ?? [],
    ),
  ]
  const score = (item: Story) => {
    const text = `${item.title} ${item.summary}`.toLowerCase()
    const date = Date.parse(item.date)
    return (
      words.filter((w) => text.includes(w)).length * 3 +
      (Number.isFinite(date) ? Math.max(0, 7 - (now - date) / 86400000) : 0)
    )
  }
  const sorted = items
    .filter(
      (i) =>
        (i.kind === 'official' || i.kind === 'community') &&
        !i.sources &&
        (!i.date || !Number.isFinite(Date.parse(i.date)) || Date.parse(i.date) >= now - 7 * 86400000),
    )
    .sort((a, b) => score(b) - score(a))
  // Start with one per publisher. Never pass preferences, saved stories or campus objects through IPC.
  const seen = new Set<string>(),
    lead: Story[] = [],
    rest: Story[] = []
  for (const i of sorted) {
    ;(seen.has(i.source) ? rest : lead).push(i)
    seen.add(i.source)
  }
  return [...lead, ...rest]
    .slice(0, 12)
    .map(({ title, source, kind, url, summary, date }) => ({
      title,
      source,
      kind: kind as Evidence['kind'],
      url,
      summary,
      date,
    }))
}
export function asStories(events: BriefEvent[], created: number): Story[] {
  return events
    .filter((e) => e.sources?.length)
    .map((e): Story => {
      const primary = e.sources.find((s) => s.kind === 'official') ?? e.sources[0]
      return {
        title: e.title,
        plain: e.summary,
        summary: e.summary,
        impact: e.impact,
        source: primary.source,
        id: 'brief:' + e.sources.map(evidenceKey).sort().join('\n'),
        category: '智能晨报',
        kind: 'brief',
        date: new Date(created).toISOString(),
        url: primary.url,
        sources: e.sources,
        score: e.score,
      }
    })
    .sort((a, b) => (b.score ?? 0) - (a.score ?? 0))
}
export function pickFront(items: Story[], limit = 3) {
  const chosen: Story[] = [],
    publishers = new Set<string>()
  for (const i of items) {
    if (!publishers.has(i.source)) {
      chosen.push(i)
      publishers.add(i.source)
    }
    if (chosen.length === limit) break
  }
  return [...chosen, ...items.filter((i) => !chosen.includes(i))].slice(0, limit)
}
export function mergeBrief(briefs: Story[], raw: Story[]) {
  const sources = new Set(briefs.flatMap((b) => b.sources?.map(evidenceKey) ?? []))
  return [...briefs, ...raw.filter((i) => i.videos || !sources.has(evidenceKey(i)))]
}
export function newEvidence(events: BriefEvent[], known: string[]) {
  const old = new Set(known)
  const now = Date.now()
  const fresh = events.filter(
    (e) =>
      e.score >= 75 &&
      e.sources.some(
        (s) =>
          s.kind === 'search' &&
          Date.parse(s.date) >= now - 7 * 86400000 &&
          Date.parse(s.date) <= now &&
          !old.has(s.url),
      ),
  )
  const urls = events.flatMap((e) => e.sources.map((s) => s.url))
  return { fresh, known: [...new Set([...known, ...urls])].slice(-500) }
}

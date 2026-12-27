import type { Story } from './news'
import type { BriefEvent } from './brief'

const day = 86400000
const chinaDay = (ms: number) => Math.floor((ms + 8 * 3600000) / day)
const product = /\b(?:chatgpt|codex|antigravity|gemini|deepseek|gpt)(?![a-z])|深度求索|谷歌反重力/i
const noise =
  /\bMDM\b|企业管理|企业管控|组织管理|管理员策略|第三方代理|代理接口|代理中转|逆向接口|proxy[-_ ]?rs|codex[-_ ]?proxy|融资|估值|股价|排行榜|跑分|传闻|据传|网传|爆料|或将|或于|rumou?r/i
const allowance =
  /额度|配额|重置|用量上限|限额|补偿|免费开放|降价|提价|订阅政策|quota|rate limits?|usage limits?|price cut|pricing change/i
const change =
  /发布|推出|新增|新模型|加入|上线|开放|下线|停用|支持|升级|修复|更新|上线|弃用|\b(?:launch\w*|introducing|release\w*|available|support\w*|deprecat\w*|added|adds|improved|new|fixes)\b/i
const coding =
  /编程|代码|开发|上下文|终端|调试|会话|审查|并行|分支|工作流|工具调用|智能体|模型|推理|插件|命令行|\b(?:git|cli|agent[s]?|code|coding|terminal|review|context|mcp|model[s]?|debugging|sdk|api)\b|(?:gpt|gemini|deepseek)[ -]?v?\d/i

export function sourceTime(item: Story | BriefEvent) {
  const sources = item.sources ?? ('date' in item ? [item] : [])
  return Math.max(
    0,
    ...sources.map((s) => Date.parse(s.date.replace(/^(\d{4})\.(\d\d)\.(\d\d)$/, '$1-$2-$3')) || 0),
  )
}
function expired(text: string, now: number) {
  if (!/重置|刷新|到账|截止|到期|结束|补偿|限时|reset|expires|until|deadline/i.test(text)) return false
  const today = chinaDay(now),
    year = new Date(today * day).getUTCFullYear()
  for (const m of text.matchAll(
    /(?:(20\d\d)\s*[年\-/.]\s*)?(\d{1,2})\s*(?:月|[\-/])\s*(\d{1,2})(?:\s*日)?/g,
  )) {
    const month = Number(m[2]),
      date = Number(m[3])
    if (month < 1 || month > 12 || date < 1 || date > 31) continue
    let target = Date.UTC(Number(m[1] || year), month - 1, date) / day
    if (!m[1] && target - today > 180) target = Date.UTC(year - 1, month - 1, date) / day
    if (!m[1] && today - target > 180) target = Date.UTC(year + 1, month - 1, date) / day
    if (target < today) return true
  }
  return false
}
export function priority(item: Story | BriefEvent, now: number) {
  if ('kind' in item && item.kind === 'edition') return 0
  const stamp = sourceTime(item)
  if (!stamp || stamp > now || now - stamp > 72 * 3600000) return 0
  if ('videos' in item && item.videos?.length) {
    const signal = item.videos[0].reset
    if (signal) return signal.target >= chinaDay(now) ? 3 : 0
    const t = item.title
    return !noise.test(t) && !/[?？]|猜测|可能|疑似/.test(t) && product.test(t) && change.test(t) && coding.test(t) ? 1 : 0
  }
  const text = `${item.title} ${item.summary}`
  if (noise.test(text) || expired(text, now)) return 0
  const brand = 'source' in item ? item.source : ''
  if (!product.test(`${brand} ${text}`)) return 0
  if (item.sources && !item.sources.some((s) => product.test(`${s.source} ${s.title} ${s.summary}`))) return 0
  const official =
    item.sources?.some((s) => s.kind === 'official' && Date.parse(s.date) >= now - 72 * 3600000) ??
    ('kind' in item && item.kind === 'official')
  if (!official && !(item.sources && (item.score ?? 0) >= 75)) return 0
  if (allowance.test(text)) return 3
  if (change.test(text) && coding.test(text)) return official ? 2 : 1
  return 0
}
export function focusToday(items: Story[], now: number) {
  return items
    .map((item) => ({ item, rank: priority(item, now) }))
    .filter((x) => x.rank)
    .sort(
      (a, b) =>
        b.rank - a.rank ||
        (b.item.score ?? 0) - (a.item.score ?? 0) ||
        sourceTime(b.item) - sourceTime(a.item),
    )
    .slice(0, 2)
    .map((x) => x.item)
}

import test from 'node:test'
import assert from 'node:assert/strict'
import { priority, focusToday, sourceTime } from '../src/focus.ts'
import { dailyTip } from '../src/tips.ts'
const now = Date.parse('2026-12-22T21:00:00+08:00')
const raw = (title, date = '2026-12-22') => ({ title, date, source: 'OpenAI', kind: 'official', summary: '' })
test('no filler for expired, enterprise or intermediary news', () => {
  const titles = [
    'Codex 额度或于 12 月 20 日早 8 点前重置',
    'Codex 12 月 20 日重置额度',
    'Antigravity CLI 增加 MDM 治理控制',
    'Codex 代理接口细化额度重置与复核逻辑',
    'GPT 编程跑分更新',
    'AI 公司融资',
  ]
  assert.deepEqual(
    focusToday(
      titles.map((t) => raw(t)),
      now,
    ),
    [],
  )
})
test('quota comes first, relevant updates limited to two', () => {
  const tool = raw('DeepSeek Harness 新增并行审查'),
    quota = raw('Codex 12 月 23 日重置额度')
  assert.deepEqual(focusToday([tool, raw('Gemini 发布编程模型'), quota], now), [quota, tool])
  assert.equal(priority(raw('GPT-6.2 发布'), now), 2)
})
test('fresh generation never substitutes for stale or unknown publication dates', () => {
  const story = {
    ...raw('Codex 额度刷新'),
    kind: 'brief',
    score: 90,
    sources: [raw('Codex 额度刷新', '2026-12-12')],
  }
  assert.equal(priority(story, now), 0)
  assert.equal(sourceTime(story), Date.parse('2026-12-12'))
  story.sources = [raw('Codex 额度刷新', '')]
  assert.equal(priority(story, now), 0)
  story.sources = [{ ...raw('Codex 额度刷新'), kind: 'search' }]
  assert.equal(priority(story, now), 3)
  assert.equal(priority({ ...story, score: 40 }, now), 0)
  assert.equal(priority({ ...story, sources: [raw('Unrelated release')] }, now), 0)
})
test('14 local prompts, stable through the day, switch at Beijing midnight', () => {
  const base = Date.parse('2026-12-22T00:00:00+08:00')
  const tips = Array.from({ length: 14 }, (_, i) => dailyTip(base + i * 86400000))
  assert.equal(new Set(tips.map((t) => t.prompt)).size, 14)
  assert.deepEqual(dailyTip(base + 86399999), tips[0])
  assert.notEqual(dailyTip(base - 1).title, tips[0].title)
  for (const t of tips) assert(t.scene && t.first && t.second && t.prompt)
})

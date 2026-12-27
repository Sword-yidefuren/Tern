import test from 'node:test'
import assert from 'node:assert/strict'
import {
  asStories,
  chooseInputs,
  dayInChina,
  defaults,
  due,
  mergeBrief,
  newEvidence,
  pickFront,
  validate,
} from '../src/brief.ts'
const at = Date.parse('2026-12-22T00:30:00Z')
const source = {
  url: 'https://openai.com/one',
  title: 'Codex',
  summary: 'release',
  kind: 'official',
  source: 'OpenAI',
  date: '2026-12-21',
}
const event = { title: '更新', summary: '说明', impact: '影响', score: 81, sources: [source] }
test('Beijing due time, opt-in, once per day and late launch', () => {
  const plan = { ...defaults, auto: true }
  assert.equal(due(at, '', defaults), false)
  assert.equal(due(at - 1, '', plan), false)
  assert.equal(due(at, '', plan), true)
  assert.equal(due(at + 3600000, dayInChina(at), plan), false)
  assert.equal(due(at + 86400000, dayInChina(at), plan), true)
})
test('plan bounds and sensitive keywords', () => {
  for (const bad of [
    { budget: 0 },
    { budget: 1.5 },
    { budget: 101 },
    { topics: ['t'.repeat(81)] },
    { topics: ['a', 'b', 'c', 'd'] },
    { topics: ['https://nbw.sztu.edu.cn/path'] },
  ])
    assert(validate({ ...defaults, ...bad }))
  assert.equal(validate({ ...defaults, topics: [] }), '')
})
test('public inputs only; strip extra properties and preserve variety', () => {
  const rows = Array.from({ length: 18 }, (_, i) => ({ ...source, title: String(i), private: 'secret' }))
  const input = chooseInputs(
    [
      ...rows,
      { ...source, source: 'Codex' },
      { ...source, kind: 'edition' },
      { ...source, kind: 'brief' },
      { ...source, date: '2020-01-01' },
    ],
    [],
    at,
  )
  assert.equal(input.length, 12)
  assert.equal(input[1].source, 'Codex')
  assert(!JSON.stringify(input).includes('secret'))
  assert.equal(
    chooseInputs(
      [
        { ...source, kind: 'edition' },
        { ...source, kind: 'brief' },
        { ...source, date: '2020-01-01' },
      ],
      [],
      at,
    ).length,
    0,
  )
})
test('avoid duplicate evidence, keep separate changelog headings and rank events', () => {
  const story = asStories([event, { ...event, sources: [] }], at)
  const all = mergeBrief(story, [
    source,
    { ...source, title: 'second' },
    { ...source, title: 'third', source: 'Codex' },
  ])
  assert.equal(all.length, 3)
  assert.equal(pickFront(all)[1].source, 'Codex')
  assert.equal(story[0].sources[0].url, source.url)
})
test('only recent, dated, new, high relevance search leads notify', () => {
  const hit = { ...event, sources: [{ ...source, kind: 'search', date: new Date().toISOString() }] }
  const one = newEvidence(
    [event, hit, { ...hit, score: 50 }, { ...hit, sources: [{ ...source, kind: 'search', date: '' }] }],
    [],
  )
  assert.equal(one.fresh.length, 1)
  assert.equal(newEvidence([hit], one.known).fresh.length, 0)
})

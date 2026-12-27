import test from 'node:test'
import assert from 'node:assert/strict'
import { stages, course, recommend, beijingDay, dailyTip } from '../src/tips.ts'

test('五阶段有稳定编号、例子和所有旧收藏对应的提示词', () => {
  assert.equal(stages.length, 5)
  assert.equal(new Set(course.map(l => l.id)).size, 16)
  assert.equal(new Set(course.map(l => l.example)).size, 16)
  for (let i = 0; i < 14; i++) {
    const old = dailyTip(i * 86400000)
    assert.ok(course.some(l => l.tip.prompt === old.prompt))
  }
})
test('北京时间跨日，未反馈轮换，已学当天保留、次日跳过', () => {
  const ms = Date.parse('2026-12-23T16:00:00Z')
  const day = beijingDay(ms - 1)
  assert.equal(beijingDay(ms), day + 1)
  const state = { day, current: recommend({ marks: {} }, day).id, marks: {} }
  assert.equal(state.current, 'accept')
  assert.equal(recommend(state, day + 1), course[1])
  state.marks.accept = 'learned'
  assert.equal(recommend(state, day), course[0])
  assert.equal(recommend(state, day, true), course[1])
  assert.equal(recommend(state, day + 1), course[1])
})
test('再练轮换、学完后回顾，未知旧编号不影响选择', () => {
  const state = { day: 1, current: 'gone', marks: { trace: 'retry' } }
  assert.equal(recommend(state, 2).id, 'trace')
  state.current = 'trace'
  assert.equal(recommend(state, 2).id, 'trace')
  state.marks.logs = 'retry'
  assert.equal(recommend(state, 2).id, 'logs')
  state.marks = Object.fromEntries(course.map(l => [l.id, 'learned']))
  assert.equal(recommend(state, 2).id, 'proof')
})

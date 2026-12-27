import { test } from 'node:test'
import assert from 'node:assert/strict'
import { todaysVideos, videoDuration, videoStories, withVideos, videoUrl } from '../src/bili.ts'
import { priority, focusToday } from '../src/focus.ts'

const published = 1798246800
const now = published * 1000
const reset = { product: 'Codex', target: 20814, key: 'Codex:20814' }
const a = { bv: 'BV1CgSLzsExH', title: 'Codex 已重置，明天继续', source: '快讯', published, reset }
const b = {
  ...a,
  bv: 'BV1fiS5zmETf',
  title: '今明重置 Codex 额度',
  source: '日报',
  published: published + 60,
}
test('同一事件保留两个原标题，按 BV 去重，历史手工链接只出现一次', () => {
  const list = videoStories([a, b, a])
  assert.equal(list.length, 2)
  assert.deepEqual(
    list.map((i) => i.title),
    [b.title, a.title],
  )
  assert.equal(list[0].url, videoUrl(b.bv))
  assert.equal(videoStories([a])[0].id, list[1].id)
  const old = { kind: 'community', url: 'https://www.bilibili.com/zh-Hans/video/' + a.bv + '/' }
  const official = { kind: 'official', date: '2026-12-22' }
  assert.deepEqual(withVideos([old, official], list), [...list, official])
})
test('待核实快讯优先，过期退回订阅列表，普通编程动态不占用额度优先级', () => {
  const items = videoStories([
    a,
    { ...b, title: 'Codex CLI 新增代码审查', reset: null },
    { ...b, bv: 'BV1MSSMz1ETi', title: 'Codex 明天重置？', reset: null },
  ])
  assert.deepEqual(
    items.map((i) => priority(i, now + 60000)),
    [1, 0, 3],
  )
  assert.equal(focusToday(items, now + 60000)[0].id, 'bili:' + a.bv)
  assert.equal(priority(items[2], now + 2 * 86400000), 0)
})
test('北京时间零点换日，今日视频不限两条，时长与章节定位', () => {
  const start = Date.parse('2026-12-27T00:00:00+08:00') / 1000
  const list = videoStories([-1, 0, 1, 2].map((t) => ({ ...a, bv: String(t), published: start + t })))
  assert.deepEqual(
    todaysVideos(list, start + 3).map((i) => i.videos[0].bv),
    ['2', '1', '0'],
  )
  assert.equal(videoUrl(a.bv, 0), videoUrl(a.bv) + '?t=0')
  assert.equal(videoUrl(a.bv, 63), videoUrl(a.bv) + '?t=63')
  assert.equal(videoDuration(63), '01:03')
  assert.equal(videoDuration(3661), '1:01:01')
})

import { test } from 'node:test'
import assert from 'node:assert/strict'
import { additions, campusHome, CampusStore, localDay, reportLabel } from '../src/campus.ts'

const today = '2026-12-21',
  previous = '2026-12-20'
const at = (hour = 8, min = 15) => new Date(2026, 11, 21, hour, min)
function report(date, flag = true) {
  return {
    date,
    articles: [
      {
        title: '模拟通知',
        department: '测试',
        summary: '',
        url: 'https://nbw.sztu.edu.cn/info/1/2.htm',
        is_new: flag,
      },
    ],
  }
}
function setup() {
  const files = new Map([[previous, report(previous)]])
  let folder = 'demo'
  const source = {
    index: async () => ({ folder, dates: [...files.keys()].sort().reverse(), error: null }),
    read: async (date) => {
      if (!files.has(date)) throw '读取失败'
      return structuredClone(files.get(date))
    },
    disconnect: async () => {
      folder = null
    },
    pick: async () => false,
  }
  return { files, store: new CampusStore(source) }
}
test('本地零点切换，未收到与无新增严格区分', async () => {
  const { files, store } = setup()
  assert.equal(localDay(at(0, 1)), today)
  await store.refresh(at())
  assert.equal(store.received, false)
  assert.equal(store.report.date, previous)
  assert.match(store.status, /尚未收到/)
  assert.match(store.timing, /通常 08:30/)
  await store.refresh(at(9))
  assert.match(store.timing, /已过/)
  files.set(today, report(today, false))
  await store.refresh(at(9))
  assert.equal(store.received, true)
  assert.match(store.status, /无新增/)
  assert.deepEqual(store.dates, [today, previous])
  assert.deepEqual(additions(store.report), [])
  await store.refresh(new Date(2026, 11, 22, 0, 1))
  assert.equal(store.received, false)
  assert.equal(store.report.date, today)
})
test('日历缺失标记、空列表不是无新增', () => {
  for (const r of [report(today, null), { date: today, articles: [] }]) {
    assert.equal(additions(r), null)
    assert.doesNotMatch(reportLabel(r), /无新增/)
  }
})
test('重读、重启不累加条目，写入失败和空结果不冲掉有效日报', async () => {
  const { files, store } = setup()
  files.set(today, report(today))
  await store.refresh(at())
  const first = store.current
  await store.refresh(at())
  assert.equal(store.current, first)
  const restarted = new CampusStore(store.source)
  await restarted.refresh(at())
  assert.deepEqual(restarted.current, first)
  files.set(today, { date: today, articles: [] })
  await store.refresh(at())
  assert.equal(store.current, first)
  assert.match(store.error, /为空/)
  files.delete(today)
  await store.refresh(at())
  assert.ok(store.failure)
  assert.equal(store.current, first)
  files.set(today, report(today, false))
  await store.refresh(at())
  assert.equal(store.error, '')
  assert.equal(additions(store.current).length, 0)
})
test('查看往期时新日报到达不打断，失败保留上期，返回后显示最新', async () => {
  const { files, store } = setup()
  await store.refresh(at())
  await store.select(previous)
  files.set(today, report(today))
  await store.refresh(at(9))
  assert.equal(store.current.date, today)
  assert.equal(store.report.date, previous)
  await store.select('2026-12-18')
  assert.equal(store.report.date, previous)
  assert.ok(store.error)
  store.followToday()
  assert.equal(store.report.date, today)
  assert.equal(store.error, '')
})
test('取消选择保留目录，切换和断开清除旧缓存', async () => {
  const { store } = setup()
  await store.refresh(at())
  const before = store.report
  await store.configure()
  assert.equal(store.report, before)
  store.source.index = async () => ({ folder: 'demo', dates: [], error: '没有权限' })
  await store.refresh(at())
  assert.equal(store.report, before)
  assert.match(store.error, /权限/)
  store.source.pick = async () => true
  store.source.index = async () => ({ folder: 'other', dates: [], error: null })
  await store.configure()
  assert.equal(store.report, null)
  assert.equal(store.folder, 'other')
  store.source.index = async () => ({ folder: null, dates: [], error: null })
  await store.configure(true)
  assert.equal(store.folder, null)
  assert.deepEqual(store.dates, [])
})
test('并发的后台检查只读一次，旧目录错误不触发额外操作', async () => {
  const { store } = setup()
  let calls = 0
  store.source.read = async () => {
    calls++
    throw '格式错误'
  }
  await Promise.all([store.refresh(at()), store.refresh(at())])
  assert.equal(calls, 1)
  assert.match(store.status, /格式错误/)
  assert.equal(store.busy, false)
})

test('冷启动跳过损坏文件、连续空日报和失败记录，保留最近有效日期', async () => {
  const { store, files } = setup()
  const good = '2026-12-17'
  files.set(good, report(good))
  files.set('2026-12-18', { date: '2026-12-18', articles: [] })
  files.set('2026-12-19', { date: '2026-12-19', articles: [] })
  files.set(previous, { date: previous, articles: [], issue: { date: previous, reason: 'parse', checked_at: '08:30:00' } })
  files.set(today, null)
  const read = store.source.read
  store.source.read = async date => {
    if (files.get(date) === null) throw '日报格式错误'
    return read(date)
  }
  await store.refresh(at())
  assert.match(store.status, /格式错误/)
  assert.equal(store.report.date, good)
  assert.equal(store.received, false)
  files.delete(today)
  await store.refresh(at())
  assert.match(store.status, /尚未收到/)
  assert.equal(store.report.date, good)
  files.set(today, { date: today, articles: [] })
  await store.refresh(at())
  assert.match(store.status, /无法确认/)
  assert.equal(store.report.date, good)
  await store.select(previous)
  assert.match(store.error, /识别通知列表/)
  assert.equal(store.report.date, good)
})

test('失败与有效日报可并存，恢复后仅对带采集记录的日报确认无新增', async () => {
  const { store, files } = setup()
  await store.refresh(at())
  const issue = { date: today, checked_at: '09:05:10', reason: 'network' }
  files.set(today, { date: today, articles: [], issue })
  await store.refresh(at())
  assert.match(store.status, /09:05.*连接学校网站失败/)
  assert.equal(store.report.date, previous)
  files.set(today, { ...report(today), issue: { ...issue, reason: 'access' } })
  await store.refresh(at())
  assert.equal(store.report.date, today)
  assert.equal(store.received, false)
  assert.match(store.status, /登录/)
  files.set(today, report(today, false))
  await store.refresh(at())
  assert.match(store.status, /日报标记无新增/)
  files.set(today, { ...report(today, false), collection: { checked_at: '09:30:00', matched: 1, new_count: 0 } })
  await store.refresh(at())
  assert.match(store.status, /已检查 1 条，确认无新增/)
  assert.equal(store.received, true)
})

function sampleNotices(titles) {
  return {
    date: today,
    articles: titles.map((title, i) => ({
      ...report(today).articles[0], title, url: 'https://nbw.sztu.edu.cn/info/1/' + i + '.htm',
    })),
  }
}

test('首页按原顺序保留所有未排除的新增，不要求命中兴趣词，不限制三条', () => {
  const data = sampleNotices([
    '图书馆开放时间调整', '教师科研经费到账', '一项补充说明', '校历更新',
    '教职工年度考核通知', '学生社团场地调整', '其他学院的公开讲座', '上期条目',
  ])
  data.articles[7].is_new = false
  const { fresh, visible, collapsed } = campusHome(data)
  assert.deepEqual(visible, [0, 2, 3, 5, 6].map(i => data.articles[i]))
  assert.equal(collapsed, 2)
  assert.deepEqual(fresh, data.articles.slice(0, 7))
  assert.equal(data.articles.length, 8)
})

test('学生和共享服务优先于教职工、科研等字样，摘要也能说明学生参与', () => {
  const data = sampleNotices([
    '教师科研项目申报通知', '师生参与的科研项目立项说明', '本科生及研究生奖学金评选',
    '研究生院面向全校开放实验室', '科研项目组实习招募', '教职工体检期间校园网维护',
    '关于学生申请科研经费的公告', '关于申报创新创业训练计划项目的通知',
  ])
  data.articles[0].summary = '请各学院同步组织学生提交材料。'
  assert.deepEqual(campusHome(data).visible, data.articles)
})

test('全部收起时仍保留新增数与原文，未收到、空日报和无新增均不虚构通知', () => {
  const data = sampleNotices([
    '关于重点研发计划重点专项项目申报指南的通知', '研究生学业奖学金评审',
    '教师职称评审', '我校教授获得科研资助', '仅限教职工的活动安排',
  ])
  const result = campusHome(data)
  assert.equal(result.collapsed, 5)
  assert.deepEqual(result.visible, [])
  assert.deepEqual(result.fresh, data.articles)
  assert.equal(reportLabel(data), '新增 5 条')
  for (const r of [null, report(today, false), report(today, null), sampleNotices([])])
    assert.deepEqual(campusHome(r), {fresh: [], visible: [], collapsed: 0})
})

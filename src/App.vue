<script setup lang="ts">
import { computed, onMounted, nextTick, reactive, ref, watch, watchEffect } from 'vue'
import { listen } from '@tauri-apps/api/event'
import { invoke } from '@tauri-apps/api/core'
import { ic, bird, art } from './art'
import { pages } from './catalog'
import { native, frame, now, statusError, start, closeMode, link, quit } from './desktop'
import { campusHome, CampusStore, dayLabel, reportLabel } from './campus'
import BiliPanel from './BiliPanel.vue'
import VideoRow from './VideoRow.vue'
import { byline, useNews, type Story } from './news'
import CampusReader from './CampusReader.vue'
import MorningColumn from './MorningColumn.vue'
import DailyTip from './DailyTip.vue'
import { dailyTip, beijingDay, recommend, type Progress } from './tips'
import LearningTip from './LearningTip.vue'
import BriefSettings from './BriefSettings.vue'
import EvidenceList from './EvidenceList.vue'
import day from './day.jpg'
import night from './night.jpg'

const appVersion = __APP_VERSION__
function pref<T>(key: string, init: T) {
  const state = ref<T>(init)
  try {
    const value = JSON.parse(localStorage.getItem(key) ?? 'null')
    if (value != null && typeof value === typeof init && Array.isArray(value) === Array.isArray(init))
      state.value = value
  } catch {}
  watch(
    state,
    (v) => {
      try {
        localStorage.setItem(key, JSON.stringify(v))
      } catch {
        statusError.value = '设置保存失败，请检查本地存储'
      }
    },
    { deep: true },
  )
  return state
}
const theme = pref('theme', 'system'),
  hide = pref('tray', true),
  reduced = pref('reduced', false),
  slim = pref('collapsed', false)
const saved = pref<string[]>('saved', []),
  snapshots = pref<Story[]>('saved-news', []),
  read = pref<(number | string)[]>('read', [])
const newsPush = pref('news-push', true),
  videoPush = pref('video-push', newsPush.value),
  newsSeen = pref<string[]>('news-seen', [])
const os = matchMedia('(prefers-color-scheme:dark)'),
  darkSystem = ref(os.matches)
const dark = computed(() => (theme.value === 'system' ? darkSystem.value : theme.value === 'dark'))
os.onchange = () => (darkSystem.value = os.matches)
const small = matchMedia('(max-width:760px)'),
  opened = ref(false),
  maxed = ref(false),
  splash = ref(true),
  splashOut = ref(false)
small.onchange = () => (opened.value = false)
watchEffect(() => {
  document.documentElement.dataset.mode = dark.value ? 'dark' : 'light'
  document.body.classList.toggle('slim', slim.value)
  document.body.classList.toggle('opened', opened.value)
  document.body.classList.toggle('still', reduced.value)
  document.body.classList.toggle('native', native)
})
watch(hide, (v) => closeMode(v))
function collapse() {
  if (small.matches) opened.value = !opened.value
  else slim.value = !slim.value
}
function replayIntro() {
  dlg.value?.close()
  intro()
}
function intro() {
  splash.value = true
  splashOut.value = false
  setTimeout(
    () => {
      splashOut.value = true
      setTimeout(() => (splash.value = false), 350)
    },
    reduced.value || matchMedia('(prefers-reduced-motion: reduce)').matches ? 80 : 730,
  )
}
const date = computed(() => new Date(now.value * 1000))
const greeting = computed(() => {
  const h = date.value.getHours()
  return h < 5 ? '夜深了' : h < 11 ? '早上好' : h < 14 ? '中午好' : h < 18 ? '下午好' : '晚上好'
})
type Page = keyof typeof pages
const names = {
  search: '搜索',
  article: '情报详情',
  settings: '设置',
  reset: '清空阅读记录',
  brief: '智能晨报',
}
const navs = Object.keys(pages) as Page[]
const page = ref<Page>('home'),
  panel = ref<keyof typeof names>('settings'),
  dlg = ref<HTMLDialogElement>()
const query = ref(''),
  note = ref(''),
  filter = ref('全部'),
  story = ref<Story>()
let toastTimer: number
function toast(t: string) {
  clearTimeout(toastTimer)
  note.value = t
  toastTimer = window.setTimeout(() => (note.value = ''), 2300)
}
const news = reactive(useNews(newsPush, videoPush, newsSeen, toast))
type Tip = ReturnType<typeof dailyTip>
const progress = pref<Progress>('learning-v1', { marks: {} })
if (!progress.value.marks || typeof progress.value.marks !== 'object' || Array.isArray(progress.value.marks))
  progress.value = { marks: {} }
const learningDay = computed(() => beijingDay(now.value * 1000))
watch(learningDay, day => {
  const current = recommend(progress.value, day).id
  progress.value = { ...progress.value, day, current }
}, { immediate: true })
const savedTips = pref<Tip[]>('saved-tips', [])
// An optional starter tip for a personal build. An explicit empty list means removed.
const starter = import.meta.env.VITE_TERN_STARTER_DATE
if (starter && /^\d{4}-\d{2}-\d{2}$/.test(starter)) {
  try {
    if (localStorage.getItem('saved-tips') === null) {
      savedTips.value = [dailyTip(Date.parse(`${starter}T12:00:00+08:00`))]
    }
  } catch { statusError.value = '无法读取技巧收藏' }
}
function toggleTip(tip: Tip) {
  const remove = savedTips.value.some(t => t.prompt === tip.prompt)
  const next = remove ? savedTips.value.filter(t => t.prompt !== tip.prompt) : [tip,...savedTips.value]
  try {
    localStorage.setItem('saved-tips', JSON.stringify(next))
    savedTips.value = next
    toast(remove ? '已取消收藏' : '这一招已加入我的收藏')
  } catch { toast('技巧未保存，请检查本地存储') }
}
const campus = reactive(
  new CampusStore({
    index: () => invoke('campus_index'),
    read: (date) => invoke('campus_report', { date }),
    pick: () => invoke('pick_campus_folder'),
    disconnect: () => invoke('disconnect_campus'),
  }),
)
const pending = computed(() => campus.busy || campus.choosing)
const campusList = computed(() => campusHome(campus.received ? campus.current : null))
const showAllNew = ref(false)
watch(() => campus.current, () => { showAllNew.value = false })
const campusItems = computed(() => showAllNew.value ? campusList.value.fresh : campusList.value.visible)
const campusStatus = computed(() =>
  campus.error
    ? '校园日报 · 暂时无法确认新增'
    : campus.received && campus.current
      ? `${dayLabel(campus.today)} · 已收到 · ${reportLabel(campus.current)}`
      : campus.folder
        ? campus.timing
        : '本地日报 · 只读',
)
const focusUrl = ref('')
let homeScroll = 0
function go(to: Page, url = '') {
  dlg.value?.close()
  opened.value = false
  filter.value = '全部'
  if (page.value === 'home' && to !== 'home') homeScroll = window.scrollY
  const back = page.value === 'campus' && to === 'home'
  focusUrl.value = url
  campus.followToday()
  page.value = to
  void nextTick(() => window.scrollTo(0, back ? homeScroll : 0))
}
function pickFolder(remove = false) {
  if (!native) return toast('请在 Windows 应用中选择文件夹')
  void campus.configure(remove)
}
function openPrevious() {
  const last = campus.current
  go('campus')
  if (last && last.date !== campus.today) void campus.select(last.date)
}
function readKey(item: Story) {
  return item.kind === 'edition' ? Number(item.id.slice(1)) : item.id
}
function hasRead(item: Story) {
  return read.value.includes(readKey(item))
}
function markRead(item: Story) {
  if (!hasRead(item)) read.value.push(readKey(item))
}
const filters = computed(() => ['全部', '未读', ...new Set(news.all.map((i) => i.category))])
const favorites = computed(() => {
  const byId = new Map([...snapshots.value, ...news.all].map((i) => [i.id, i]))
  return [...saved.value].reverse().flatMap((id) => byId.get(id) ?? [])
})
const list = computed(() =>
  page.value === 'save'
    ? favorites.value
    : news.all.filter(
        (i) =>
          filter.value === '全部' || (filter.value === '未读' ? !hasRead(i) : i.category === filter.value),
      ),
)
function fav(item: Story) {
  const remove = saved.value.includes(item.id)
  saved.value = remove ? saved.value.filter((id) => id !== item.id) : [...saved.value, item.id]
  if (remove) snapshots.value = snapshots.value.filter((i) => i.id !== item.id)
  else if (item.kind !== 'edition') snapshots.value.push(item)
  toast(remove ? '已取消收藏' : '已加入我的收藏')
}
function markAll() {
  read.value = [...new Set([...read.value, ...news.all.map(readKey)])]
}
const hits = computed(() => {
  const text = query.value.trim().toLowerCase()
  const ai = new Map([...news.all, ...favorites.value].map((i) => [i.id, i]))
  return [
    ...(campus.current?.articles ?? []).map((a) => ({
      title: a.title,
      tag: `校园 · ${dayLabel(campus.current!.date)}`,
      text: a.department + a.summary,
      run: () => go('campus', a.url),
    })),
    ...Array.from(ai.values(), (i) => ({
      title: i.title,
      tag: 'AI 情报',
      text: i.source + i.category + i.summary + i.plain + i.impact,
      run: () => pop('article', i),
    })),
  ].filter((h) => (h.title + h.tag + h.text).toLowerCase().includes(text))
})
async function pop(type: keyof typeof names, item?: Story) {
  opened.value = false
  note.value = ''
  panel.value = type
  if (item) {
    story.value = item
    markRead(item)
  }
  if (type === 'search') query.value = ''
  await nextTick()
  if (!dlg.value) return
  if (!dlg.value.open) dlg.value.showModal()
  dlg.value.scrollTop = 0
  if (type === 'search') dlg.value.querySelector<HTMLElement>('input')?.focus()
}
function outside(e: MouseEvent) {
  const d = dlg.value
  if (d && e.target === d) {
    const b = d.getBoundingClientRect()
    if (e.clientX < b.left || e.clientX > b.right || e.clientY < b.top || e.clientY > b.bottom) d.close()
  }
}
function reset() {
  savedTips.value = []
  saved.value = []
  snapshots.value = []
  read.value = []
  go('home')
  toast('已清空收藏和已读记录')
}
onMounted(async () => {
  window.addEventListener('keydown', (e) => {
    if (e.isComposing) return
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
      e.preventDefault()
      void pop('search')
    }
    if (e.key === 'Escape') opened.value = false
  })
  closeMode(hide.value)
  intro()
  void start()
  if (!native) return
  void news.subscribe()
  void campus.refresh()
  const tick = () => {
    if (!news.busy) void news.brief.tick()
  }
  void Promise.all([news.check(), news.brief.init()]).then(tick)
  window.setInterval(tick, 60000)
  window.addEventListener('focus', tick)
  const checkFolder = () => {
    if (campus.folder) void campus.refresh()
  }
  window.setInterval(checkFolder, 60000)
  window.addEventListener('focus', checkFolder)
  window.setInterval(() => void news.check(), 15 * 60000)
  await listen('refresh-news', () => {
    void news.check(true)
    checkFolder()
  })
  if (frame) {
    const w = frame
    await w.show()
    const update = async () => (maxed.value = await w.isMaximized())
    await update()
    await w.onResized(update)
  }
})
</script>
<template>
  <div v-if="splash" id="splash" :class="{ out: splashOut }" v-html="bird(74)" />
  <div id="veil" @click="collapse" />
  <div v-if="frame" class="frame">
    <div class="drag" data-tauri-drag-region>
      <b>{{ pages[page] }}</b>
    </div>
    <button title="最小化" @click="frame.minimize()">
      <svg width="12" height="12"><path d="M1 6h10" stroke="currentColor" /></svg>
    </button>
    <button :title="maxed ? '还原' : '最大化'" @click="frame.toggleMaximize()">
      <svg width="13" height="13" fill="none" stroke="currentColor">
        <path :d="maxed ? 'M3.5 3.5v-2h8v8h-2m-8-6h8v8h-8z' : 'M1.5 1.5h10v10h-10z'" />
      </svg>
    </button>
    <button
      :title="hide ? '收到托盘' : '退出'"
      class="exit"
      aria-label="关闭"
      @click="frame.close()"
      v-html="ic('close', 17)"
    />
  </div>
  <aside id="side">
    <div class="between logo">
      <button class="word" aria-label="Tern 首页" @click="go('home')">
        <i v-html="bird(28)" /><span>Tern</span></button
      ><button class="icon" title="展开或收起侧栏" @click="collapse" v-html="ic('side', 18)" />
    </div>
    <nav>
      <template v-for="id in navs" :key="id">
        <div v-if="id === 'news'" class="channel-label"><span>信息频道</span></div>
        <button
          class="nav"
          :data-page="id"
          :class="{ on: page === id }"
          :title="pages[id]"
          :aria-current="page === id ? 'page' : undefined"
          @click="go(id)"
        >
          <i v-html="ic(id)" /><label>{{ pages[id] }}</label>
        </button>
      </template>
    </nav>
    <div class="bottom">
      <button class="nav search" @click="pop('search')" title="搜索 Ctrl+K">
        <i v-html="ic('search')" /><label>搜索</label><span class="key">Ctrl K</span>
      </button>
      <button class="nav" title="设置" @click="pop('settings')">
        <i v-html="ic('setup')" /><label>设置</label>
      </button>
    </div>
  </aside>
  <main>
    <div id="mobilebar" class="mobile between">
      <button title="菜单" class="icon" @click="collapse" v-html="ic('menu')" /><button
        class="word"
        @click="go('home')"
      >
        <i v-html="bird(26)" />Tern</button
      ><button
        class="icon"
        title="切换外观"
        @click="theme = dark ? 'light' : 'dark'"
        v-html="ic(dark ? 'sun' : 'moon')"
      />
    </div>
    <div id="page" :key="page" class="appear">
      <div v-if="statusError" class="between info" role="alert">
        {{ statusError }}<button class="icon" title="关闭" @click="statusError = ''" v-html="ic('close')" />
      </div>
      <template v-if="page === 'home'">
        <header class="landscape">
          <img :src="dark ? night : day" alt="" />
          <div class="wrap">
            <h1>{{ greeting }}</h1>
            <p>
              {{ date.getMonth() + 1 }} 月 {{ date.getDate() }} 日　{{
                date.toLocaleDateString('zh-CN', { weekday: 'long' })
              }}
            </p>
          </div>
        </header>
        <div class="wrap morning">
          <div class="summary-strip">
            <button @click="go('news')">AI 情报 · {{ news.status }}</button
            ><button @click="go('campus')">校园 · {{ campus.status }}</button>
          </div>
          <MorningColumn
            channel="news"
            :status="news.status"
            :busy="news.busy"
            :failed="!!news.failure || !!news.brief.error"
            more="查看全部情报"
            @refresh="news.check(true)"
            @more="go('news')"
          >
            <template #tools
              ><button
                class="icon"
                title="智能晨报 · DeepSeek"
                @click="pop('brief')"
                v-html="ic('spark', 20)"
            /></template>
            <template v-if="native">
              <div class="between video-header">
                <h3>B 站动态<small v-if="news.today.length">今日 {{ news.today.length }} 条</small></h3>
                <button v-if="news.subscription.videos.length" class="more" @click="go('news'); filter = 'B 站订阅'">
                  全部投稿<i v-html="ic('right', 14)" />
                </button>
              </div>
              <small v-if="news.subscriptionError || news.subscription.feeds.some(f => f.error)" class="caution">部分订阅暂未更新，可在 AI 情报查看状态</small>
              <small v-else-if="!news.today.length">{{ news.subscription.feeds.length && news.subscription.feeds.every(f=>f.checked) ? '今天暂无新投稿' : '正在同步合集…' }}</small>
              <VideoRow v-for="item in news.today" :key="item.id" :video="item.videos[0]" :seen="hasRead(item)" @opened="markRead(item)" />
            </template>
            <h3 v-if="news.front.length" style="margin-top:18px;font-size:14px">今日关注</h3>
            <button class="headline" v-for="item in news.front" :key="item.id" @click="pop('article', item)">
              <small :class="{ caution: item.kind === 'community' }">{{ byline(item) }}</small><strong>{{
                item.title
              }}</strong
              ><span>{{ item.summary || item.plain }}</span
              ><i v-html="ic('right', 17)" />
            </button>
            <LearningTip v-model="progress" :day="learningDay" :saved="savedTips" @toggle="toggleTip" />
          </MorningColumn>
          <MorningColumn
            channel="campus"
            :status="campusStatus"
            :busy="pending"
            :failed="!!campus.error"
            :ok="campus.received"
            :more="
              campus.received && campus.current ? `查看本期全部 ${campus.current.articles.length} 条` : ''
            "
            @refresh="campus.refresh()"
            @more="go('campus')"
          >
            <button
              v-if="campusList.collapsed"
              class="campus-toggle"
              :aria-expanded="showAllNew"
              @click="showAllNew = !showAllNew"
            >
              {{ showAllNew ? '收起' : '展开已收起的' }} {{ campusList.collapsed }} 条通知
              <span aria-hidden="true">{{ showAllNew ? '−' : '＋' }}</span>
            </button>
            <button
              class="headline"
              v-for="item in campusItems"
              :key="item.url"
              @click="go('campus', item.url)"
            >
              <small>{{ item.department || '深圳技术大学' }}</small><strong>{{ item.title }}</strong
              ><span>{{ item.summary || '摘要缺失，请查看学校原文。' }}</span
              ><i v-html="ic('right', 17)" />
            </button>
            <div v-if="!campusList.fresh.length" class="morning-note">
              <h3 class="row">
                <i v-html="ic(campus.received ? 'book' : 'clock')" />{{
                  campus.received && campus.current ? reportLabel(campus.current) : campus.status
                }}
              </h3>
              <template v-if="!campus.folder"
                ><p>选择旧脚本的日报目录，只在本机读取，不会重复推送微信。</p>
                <button class="ctrl pick" :disabled="pending" @click="pickFolder()">
                  选择日报文件夹
                </button></template
              >
              <template v-else-if="!campus.received">
                <p v-if="campus.current">最近有效日报为 {{ dayLabel(campus.current.date) }}{{ campus.current.collection ? ' ' + campus.current.collection.checked_at.slice(0, 5) : '' }}。</p>
                <p v-else>{{ campus.error ? '暂无可显示的有效日报。' : '收到后会自动显示在这里。' }}</p>
                <button v-if="campus.current" class="ctrl" @click="openPrevious">
                  查看 {{ dayLabel(campus.current.date) }}
                </button>
                <button v-if="campus.error" class="plain" :disabled="pending" @click="campus.refresh()">
                  重新检查本地文件
                </button>
                <button
                  v-if="campus.error || !campus.current"
                  class="plain"
                  :disabled="pending"
                  @click="pickFolder()"
                >
                  更换目录
                </button>
              </template>
              <p v-else>可以打开本期日报核对全部通知。</p>
            </div>
          </MorningColumn>
        </div>
      </template>
      <CampusReader
        v-else-if="page === 'campus'"
        class="wrap"
        :report="campus.report"
        :dates="campus.dates"
        :status="campus.status"
        :busy="pending"
        :configured="!!campus.folder"
        :focus-url="focusUrl"
        :selected-date="campus.date"
        :failed="!!campus.error"
        @back="go('home')"
        @pick="pickFolder()"
        @select="campus.select($event)"
        @retry="campus.select(campus.date)"
      />
      <section v-else class="wrap">
        <div class="title between">
          <h1>{{ pages[page] }}</h1>
          <div v-if="page === 'news'" class="row">
            <small>{{ news.status }}</small><button
              class="icon"
              title="更新情报"
              :disabled="news.busy"
              @click="news.check(true)"
              v-html="ic('refresh')"
            />
          </div>
        </div>
        <template v-if="page === 'news'">
          <div class="digest-bar between">
            <div>
              <b>智能晨报</b
              ><small>{{
                news.brief.configured
                  ? news.brief.plan.auto
                    ? '每天 08:30 · 北京时间'
                    : '按需生成'
                  : '配置 DeepSeek，搜索关注主题并生成中文解读'
              }}</small>
              <small v-if="news.brief.stamp"
                >上期生成于 {{ news.brief.stamp }} · {{ news.brief.stories.length }} 件事</small
              >
              <small class="caution" v-if="news.brief.error || news.brief.edition?.warning">{{
                news.brief.error || news.brief.edition?.warning
              }}</small>
            </div>
            <button class="ctrl" @click="pop('brief')">
              <i v-html="ic('spark', 17)" />{{
                news.brief.busy ? '正在生成…' : news.brief.configured ? '查看与生成' : '配置晨报'
              }}
            </button>
          </div>
          <BiliPanel v-if="native" :data="news.subscription" :enabled="newsPush" :uploads="videoPush" :error="news.subscriptionError" />
          <div class="filters">
            <button
              v-for="f in filters"
              :key="f"
              class="filter"
              :class="{ on: filter === f }"
              @click="filter = f"
            >
              {{ f }}</button><button class="plain" @click="markAll">全部已读</button>
          </div>
          <p v-if="news.failure" class="info">{{ news.failure }}</p>
        </template>
        <template v-if="page === 'save'">
          <DailyTip v-for="tip in savedTips" :key="tip.prompt" :tip="tip" saved archive @toggle="toggleTip(tip)" />
        </template>
        <div class="article-row" v-for="item in list" :key="item.id">
          <div v-if="item.videos?.length" class="flex">
            <VideoRow v-for="v in item.videos" :key="v.bv" :video="v" :seen="hasRead(item)" @opened="markRead(item)" />
          </div>
          <button v-else class="headline" :class="{ seen: hasRead(item) }" @click="pop('article', item)">
            <small :class="{ caution: item.kind === 'community' }">{{ byline(item) }}</small><strong>{{
              item.title
            }}</strong
            ><span>{{ item.kind === 'edition' ? item.plain : item.summary || item.plain }}</span>
          </button>
          <button
            class="icon"
            :title="saved.includes(item.id) ? '取消收藏' : '收藏'"
            @click="fav(item)"
            v-html="ic('save', 18, saved.includes(item.id))"
          />
        </div>
        <div v-if="!list.length && !(page === 'save' && savedTips.length)" class="empty">
          <h3>{{ page === 'save' ? '还没有收藏' : '没有符合条件的情报' }}</h3>
          <button class="ctrl" @click="go('news')">浏览全部情报</button>
        </div>
      </section>
    </div>
  </main>
  <dialog
    ref="dlg"
    :aria-label="names[panel]"
    @click="outside"
    @close="() => { note = ''; if (panel === 'brief') panel = 'settings' }"
  >
    <div class="between dtop">
      <b>{{ names[panel] }}</b><button
        class="icon"
        title="关闭"
        @click="dlg?.close()"
        v-html="ic('close', 20)"
      />
    </div>
    <div class="dmain" :key="panel">
      <template v-if="panel === 'settings'">
        <button class="digest-entry between" @click="pop('brief')">
          <b class="row"><i v-html="ic('spark')" />智能晨报</b
          ><span class="row"
            >{{ news.brief.configured ? 'DeepSeek Flash' : '未配置' }}<i v-html="ic('right')"
          /></span>
        </button>
        <h3>校园公文通</h3>
        <p class="folder">
          {{ campus.folder || '未选择日报文件夹' }}<br />{{
            campus.actionError || '仅在本机读取日报，不会启动旧脚本。'
          }}
        </p>
        <div class="row">
          <button class="ctrl" :disabled="pending" @click="pickFolder()">
            {{ campus.folder ? '更换目录' : '选择日报文件夹' }}</button><button
            v-if="campus.folder"
            class="plain"
            :disabled="pending"
            @click="pickFolder(true)"
          >
            断开目录
          </button>
        </div>
        <h3 class="space">外观</h3>
        <div class="filters">
          <button
            v-for="(n, i) in ['跟随系统', '浅色', '深色']"
            :key="n"
            class="filter"
            :class="{ on: theme === ['system', 'light', 'dark'][i] }"
            @click="theme = ['system', 'light', 'dark'][i]"
          >
            {{ n }}
          </button>
        </div>
        <div class="between detail">
          减少动效<button
            class="switch"
            role="switch"
            aria-label="减少动效"
            :aria-checked="reduced"
            @click="reduced = !reduced"
          >
            <i />
          </button>
        </div>
        <div v-if="native" class="between detail">
          关闭窗口时收到托盘<button
            class="switch"
            role="switch"
            aria-label="关闭窗口时收到托盘"
            :aria-checked="hide"
            @click="hide = !hide"
          >
            <i />
          </button>
        </div>
        <div v-if="native" class="between detail">
          B 站普通新投稿提醒<button
            class="switch" role="switch" aria-label="B 站普通新投稿提醒"
            :aria-checked="videoPush" @click="videoPush = !videoPush"
          ><i /></button>
        </div>
        <div v-if="native" class="between detail">
          额度相关公开消息提醒<button
            class="switch"
            role="switch"
            aria-label="额度相关公开消息提醒"
            :aria-checked="newsPush"
            @click="newsPush = !newsPush"
          >
            <i />
          </button>
        </div>
        <div class="between detail">启动画面<button class="ctrl" @click="replayIntro">重新播放</button></div>
        <div class="between detail">
          阅读记录与收藏<button class="ctrl" @click="pop('reset')">清空</button>
        </div>
        <div class="info">
          Tern · {{ appVersion }}<br />运行时每 15 分钟检查 AI
          公开来源，每分钟检查本地日报。完全退出后停止检查。
        </div>
        <button v-if="native" class="plain space" @click="quit">退出 Tern</button>
      </template>
      <BriefSettings
        v-else-if="panel === 'brief'"
        :brief="news.brief"
        :refreshing="news.busy"
        @view="() => { go('news'); filter = '智能晨报' }"
      />
      <template v-else-if="panel === 'reset'"
        ><p>清空本机所有收藏和已读记录？保留学习进度和日报文件。</p>
        <div class="between">
          <button class="ctrl" @click="pop('settings')">返回</button
          ><button class="solid" @click="reset">确认清空</button>
        </div></template
      >
      <template v-else-if="panel === 'article' && story">
        <div v-if="story.kind === 'edition'" class="articleart" v-html="art(Number(story.id.slice(1)))" />
        <h2>{{ story.title }}</h2>
        <small>{{ byline(story) }}</small>
        <p>{{ story.plain }}</p>
        <div class="info">
          <h3>对你的影响</h3>
          {{ story.impact }}
        </div>
        <div v-if="story.videos" class="space">
          <h3>原视频 · 北京时间</h3>
          <VideoRow v-for="v in story.videos" :key="v.bv" :video="v" />
        </div>
        <EvidenceList v-else-if="story.sources" :sources="story.sources" :created="story.date" />
        <details v-else-if="story.summary" class="space" :open="story.kind === 'edition'">
          <summary>{{ story.kind === 'edition' ? '具体变化' : '查看原文摘要' }}</summary>
          <p>{{ story.summary }}</p>
        </details>
        <div class="between space">
          <small v-if="story.videos">社区线索 · 待核实</small>
          <button v-else-if="!story.sources" class="ctrl" @click="link(story.url)">
            阅读原文<i v-html="ic('ext', 16)" />
          </button>
          <small v-else>AI 解读仅供参考，请核对来源。</small
          ><button
            class="icon"
            title="收藏或取消收藏"
            @click="fav(story)"
            v-html="ic('save', 18, saved.includes(story.id))"
          />
        </div>
        <p v-if="statusError" role="alert">{{ statusError }}</p>
      </template>
      <template v-else>
        <input
          v-model="query"
          class="field"
          placeholder="搜索 AI 情报和首页这期公文…"
          @keydown.enter.prevent="!$event.isComposing && hits[0]?.run()"
        />
        <div class="results">
          <button class="result" v-for="(hit, i) in hits" :key="i" @click="hit.run()">
            {{ hit.title }}<small>{{ hit.tag }}</small>
          </button>
          <p v-if="!hits.length">没有匹配的内容。</p>
        </div>
      </template>
    </div>
    <div v-if="note" class="notice" role="status">{{ note }}</div>
  </dialog>
  <div v-if="note" id="toast" class="show" role="status">{{ note }}</div>
</template>

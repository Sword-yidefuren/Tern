<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { ic } from './art'
import type { CampusReport } from './campus'
import CampusOriginal from './CampusOriginal.vue'

const props = defineProps<{
  report: CampusReport | null
  dates: string[]
  status: string
  busy: boolean
  configured: boolean
  focusUrl: string
  selectedDate: string
  failed: boolean
}>()
const emit = defineEmits<{
  back: []
  select: [date: string]
  pick: []
  retry: []
}>()

const articles = computed(() => props.report?.articles ?? [])
const fresh = computed(() => articles.value.filter(item => item.is_new === true))
const unknown = computed(() => articles.value.some(item => item.is_new === null))
const fallback = computed(() => !!props.report && !!props.selectedDate && props.selectedDate !== props.report.date)
const onlyNew = ref(false)
const rows = computed(() => onlyNew.value ? fresh.value : articles.value)
const selectedUrl = ref('')
const current = computed(() => rows.value.find(item => item.url === selectedUrl.value) ?? rows.value[0])
const detailOpen = ref(false)
const list = ref<HTMLElement>()
const detail = ref<HTMLElement>()
const listBack = ref<HTMLButtonElement>()

function selectDate(event: Event) {
  const picker = event.target as HTMLSelectElement
  const date = picker.value
  // Keep the menu usable even when today's request fell back to an earlier issue.
  picker.value = ''
  if (date) emit('select', date)
}

function highlightedRow() {
  return list.value?.querySelector<HTMLButtonElement>('[aria-current="true"]')
}

// A same-date background refresh must not reset the reader or the list scroll.
watch([() => props.report?.date, () => props.focusUrl], async () => {
  onlyNew.value = false
  selectedUrl.value = props.focusUrl
  detailOpen.value = !!props.focusUrl && articles.value.some(item => item.url === props.focusUrl)
  await nextTick()
  if (list.value) list.value.scrollTop = 0
  if (detail.value) detail.value.scrollTop = 0
  if (detailOpen.value) highlightedRow()?.scrollIntoView({ block: 'nearest' })
}, { immediate: true })

function filterRows(newOnly: boolean) {
  if (onlyNew.value === newOnly) return
  onlyNew.value = newOnly
  selectedUrl.value = ''
  detailOpen.value = false
  if (list.value) list.value.scrollTop = 0
}

async function openArticle(url: string) {
  selectedUrl.value = url
  detailOpen.value = true
  await nextTick()
  if (listBack.value?.offsetWidth) detail.value?.focus({ preventScroll: true })
}

async function showList() {
  detailOpen.value = false
  await nextTick()
  highlightedRow()?.focus({ preventScroll: true })
}
</script>

<template>
  <section class="campus-reader" aria-label="校园公文通" :aria-busy="busy">
    <div class="reader-head">
      <button class="plain" @click="emit('back')"><i v-html="ic('back')" />返回今日</button>
      <div class="reader-title">
        <h1>校园公文通</h1>
        <label v-if="configured && dates.length" class="archive">
          <svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" aria-hidden="true">
            <rect x="3" y="5" width="18" height="16" rx="3" />
            <path d="M3 10h18M8 3v4m8-4v4M8 15h1" />
          </svg>
          往期日报
          <select aria-label="选择日报日期" :disabled="busy" @change="selectDate">
            <option value="" disabled selected>选择日报日期</option>
            <option v-for="date in dates" :key="date" :value="date">{{ date }}</option>
          </select>
        </label>
      </div>
      <p v-if="report" class="issue">
        <span v-if="fallback || failed">当前显示：</span>{{ report.date }} {{ report.collection?.checked_at.slice(0, 5) }} 日报　/　<template v-if="!articles.length">未读到通知，新增数量未知</template><template v-else>共 {{ articles.length }} 条，{{ unknown ? '新增数量未知' : `新增 ${fresh.length} 条` }}</template>
      </p>
      <div v-if="!report || failed || fallback || !configured || !articles.length" class="reader-state" role="status">
        <div>
          <p v-if="selectedDate && (fallback || failed)">所选日期：{{ selectedDate }}</p>
          <p v-if="report && !articles.length && !busy && !failed && !fallback">日报内容为空，请重新检查。</p>
          <p v-else>{{ busy ? '正在读取日报…' : status || (!configured ? '请选择日报所在文件夹' : failed ? '日报读取失败' : '尚未收到所选日期的日报') }}</p>
        </div>
        <button v-if="configured" class="ctrl" :disabled="busy" @click="emit('retry')">{{ failed ? '重试' : '重新检查' }}</button>
        <button v-if="!configured || failed || !report" :class="configured ? 'plain' : 'solid'" :disabled="busy" @click="emit('pick')">
          {{ configured ? '更换目录' : '选择日报文件夹' }}
        </button>
      </div>
    </div>

    <div v-if="report && articles.length" class="panes" :class="{ reading: detailOpen && current }">
      <div class="index-pane">
        <div class="choices" role="group" aria-label="筛选公文">
          <button :aria-pressed="!onlyNew" @click="filterRows(false)">本期全部 {{ articles.length }}</button>
          <button :aria-pressed="onlyNew" @click="filterRows(true)">{{ unknown ? '已标新增' : '仅看新增' }} {{ fresh.length }}</button>
        </div>
        <div ref="list" class="notices">
          <button v-for="item in rows" :key="item.url" class="item" :aria-current="current?.url === item.url" @click="openArticle(item.url)">
            <span class="byline">{{ item.department || '未注明部门' }}<b v-if="item.is_new">新增</b></span>
            <span>{{ item.title }}</span>
          </button>
          <p v-if="!rows.length" class="no-rows" role="status">
            {{ unknown ? '本期没有明确标记为新增的通知' : '本期无新增通知' }}
          </p>
        </div>
      </div>
      <article v-if="current" :key="current.url" ref="detail" class="preview" tabindex="-1" :aria-label="current.title">
        <button ref="listBack" class="plain list-back" @click="showList"><i v-html="ic('back')" />返回列表</button>
        <p>{{ current.department || '未注明部门' }}　/　{{ report.date }} 日报</p>
        <h2>{{ current.title }}</h2>
        <h3>通知摘要</h3>
        <p class="summary">{{ current.summary || '这份日报没有提供摘要，请查看学校原文。' }}</p>
        <CampusOriginal :url="current.url" />
        <p>摘要来自本地日报，可能不完整。</p>
      </article>
    </div>
  </section>
</template>

<style scoped>
.campus-reader {
  container-type: inline-size;
  display: flex;
  flex-direction: column;
  height: var(--campus-reader-height, calc(100dvh - 100px));
  min-height: 350px;
  overflow-wrap: anywhere;
}
.reader-head { padding: clamp(8px, 2.5vh, 24px) 0 clamp(14px, 3vh, 30px); }
.reader-head > .plain, .list-back { margin-left: -12px; padding: 7px 10px; gap: 4px; }
.reader-title, .byline { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
.reader-title { margin: clamp(10px, 2.6vh, 26px) 0 10px; }
.reader-title h1 { font-size: 29px; }
.archive { position: relative; display: flex; align-items: center; gap: 10px; padding: 9px 17px; border-radius: 9px; border: 1px solid var(--line); white-space: nowrap; }
.archive select { position: absolute; inset: 0; width: 100%; height: 100%; opacity: 0; cursor: pointer; }
.archive:focus-within { outline: 2px solid var(--accent); outline-offset: 3px; }
.archive:hover, .item:hover { background: var(--hover); }
.issue, .preview p, .preview h3, .no-rows { color: var(--sub); }
.issue { font-size: 15px; }
.reader-state { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; margin-top: 16px; background: var(--hover); padding: 12px 16px; border-radius: 12px; }
.reader-state > div { flex: 1 1 200px; }
.panes { border-top: 1px solid var(--line); flex: 1; min-height: 230px; display: grid; grid-template-columns: 40% minmax(0,1fr); grid-template-rows: minmax(0,1fr); }
.index-pane { display: flex; flex-direction: column; min-width: 0; border-right: 1px solid var(--line); padding-right: clamp(14px, 2.6cqw, 30px); }
.choices { display: flex; gap: clamp(16px, 3.6cqw, 36px); padding: 18px 0; }
.choices button { padding: 6px 2px 9px; font-size: 15px; color: var(--sub); border-radius: 0; border-bottom: 2px solid transparent; }
.choices button:hover { color: var(--ink); border-color: var(--line); }
.choices [aria-pressed=true] { font-weight: 600; color: var(--ink); border-color: currentColor; }
.notices, .preview { overflow-y: auto; scrollbar-width: thin; scrollbar-color: var(--line) transparent; }
.item { position: relative; width: 100%; display: grid; justify-content: stretch; text-align: left; gap: 6px; padding: 14px 16px; margin-bottom: 6px; font-size: 16px; }
.item:focus-visible { outline-offset: -2px; }
.item > span:last-child { display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
.item:not([aria-current=true])::after { content: ''; position: absolute; inset: auto 16px -3px; border-bottom: 1px solid var(--line); }
.item[aria-current=true] { background: var(--sel); font-weight: 600; }
.byline { color: var(--sub); font-size: 13px; font-weight: 400; }
.byline b { flex: none; font-size: 12px; color: light-dark(#356849, #91cbab); }
.no-rows { padding: 22px 0; }
.preview { padding: 36px 0 16px clamp(22px, 4.5cqw, 50px); outline: none; }
.preview h2 { margin: 26px 0 34px; padding-bottom: 26px; border-bottom: 1px solid var(--line); font-size: 25px; }
.preview h3 { font-size: 14px; margin-bottom: 20px; }
.preview .summary { color: var(--ink); font-size: 17px; line-height: 2.15; white-space: pre-wrap; }
.list-back { display: none; }
@container (max-width: 700px) {
  .panes { grid-template-columns: minmax(0,1fr); }
  .index-pane, .preview { grid-area: 1 / 1; padding: 0; border: none; }
  /* Keep both scroll containers mounted while navigating on a narrow display. */
  .reading .index-pane, .panes:not(.reading) .preview { visibility: hidden; }
  .list-back { display: inline-flex; margin: 10px 0 16px; }
  .reader-title h1 { font-size: 24px; }
  .preview h2 { font-size: 22px; margin: 14px 0 20px; padding-bottom: 16px; }
  .preview .summary { font-size: 16px; line-height: 1.9; }
}
@media (max-height: 650px) {
  .reader-head { padding: 4px 0 10px; }
  .reader-title { margin: 4px 0; }
  .choices { padding: 8px 0; }
  .preview { padding-top: 10px; }
}
</style>

<script setup lang="ts">
import { computed, ref } from 'vue'
import DailyTip from './DailyTip.vue'
import { course, stages, recommend, type Progress, type Mark, type dailyTip } from './tips'

type Tip = ReturnType<typeof dailyTip>
const props = defineProps<{ day: number; saved: Tip[] }>()
defineEmits<{ toggle: [tip: Tip] }>()
const state = defineModel<Progress>({ required: true })
const current = computed(() => recommend(state.value, props.day))
const stage = computed(() => stages.findIndex(s => s.items.includes(current.value)))
const mark = computed(() => state.value.marks[current.value.id])
const count = (items: typeof course) => items.filter(l => state.value.marks[l.id] === 'learned').length
const path = ref<HTMLDetailsElement>()
function select(id: string) {
  state.value = { ...state.value, day: props.day, current: id }
  if (path.value) path.value.open = false
}
function rate(value: Mark) {
  const marks = { ...state.value.marks }
  if (mark.value === value) delete marks[current.value.id]
  else marks[current.value.id] = value
  state.value = { ...state.value, marks }
}
</script>
<template>
  <DailyTip :tip="current.tip" :saved="saved.some(t => t.prompt === current.tip.prompt)" @toggle="$emit('toggle', current.tip)">
    <template #path>
      <details ref="path" class="path">
        <summary>学习路径 · {{ stage + 1 }}/5 {{ stages[stage].name }} · 已学 {{ count(course) }}/{{ course.length }}</summary>
        <div v-for="(group, i) in stages" :key="group.name" class="group">
          <strong>{{ i + 1 }}. {{ group.name }} · {{ count(group.items) }}/{{ group.items.length }}</strong>
          <button v-for="item in group.items" :key="item.id" :aria-current="item === current ? 'step' : undefined" @click="select(item.id)">
            <span>{{ item.tip.title }}</span>
            <small>{{ state.marks[item.id] === 'learned' ? '已学' : state.marks[item.id] === 'retry' ? '再练' : item === current ? '当前' : '未学' }}</small>
          </button>
        </div>
      </details>
    </template>
    <template #actions>
      <button class="ctrl" :aria-pressed="mark === 'learned'" @click="rate('learned')">学会了</button>
      <button class="ctrl" :aria-pressed="mark === 'retry'" @click="rate('retry')">没看懂</button>
    </template>
    <aside v-if="mark" aria-live="polite">
      <template v-if="mark === 'retry'">
        <strong>换个例子</strong><p>{{ current.example }}</p>明天优先复习，再点「没看懂」可撤销。
      </template>
      <template v-else>
        {{ count(course) === course.length ? '全部练完了，随时可以回顾。' : '已学会，再点一次可撤销。' }}
        <button class="ctrl" @click="select(recommend(state, day, true).id)">{{ count(course) === course.length ? '回顾下一招' : '下一招' }}</button>
      </template>
    </aside>
  </DailyTip>
</template>
<style scoped>
.path, aside { margin-top:12px; color:var(--sub); font-size:13px }
.path summary { max-width:100%; cursor:pointer }
.group, aside { border-left:2px solid var(--line); padding-left:12px }
.group { margin:14px 0 }
.group button { display:flex; justify-content:space-between; gap:8px; width:100%; text-align:left; padding:6px; border-radius:6px; color:var(--sub); font-size:14px }
.group small { flex:none; align-self:center }
.group button:hover, [aria-current=step] { background:var(--rail); color:var(--ink) }
.ctrl[aria-pressed=true] { color:var(--paper, var(--rail)); background:var(--ink) }
strong, aside p { color:var(--ink) }
aside p { margin:4px 0 8px; line-height:1.7 }
aside button { margin-left:6px }
</style>

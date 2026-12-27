<script setup lang="ts">
import { computed, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { videoTime, type Subscriptions } from './bili'
import { errorText } from './desktop'

const props = defineProps<{ data: Subscriptions; enabled: boolean; uploads: boolean; error: string }>()
const working = ref(false),
  result = ref('')
const status = computed(() => {
  const feeds = props.data.feeds
  const ok = feeds.filter((f) => f.checked && !f.error).length
  if (props.error) return '连接异常'
  if (!feeds.length) return '正在连接…'
  if (feeds.some((f) => f.busy)) return '正在检查…'
  return (
    ok +
    '/' +
    feeds.length +
    (feeds.some((f) => f.error) ? ' 正常 · 等待重试' : ok === feeds.length ? ' 正常' : ' 已检查')
  )
})
async function test() {
  working.value = true
  try {
    await invoke('test_notification')
    result.value = '已提交给 Windows。若未看到横幅，请查看通知中心和勿扰设置。'
  } catch (e) {
    result.value = errorText(e)
  } finally {
    working.value = false
  }
}
</script>
<template>
  <details class="subscriptions">
    <summary>
      <b>B 站订阅</b>
      <small :class="{ caution: error || data.warning || data.feeds.some((f) => f.error) }">{{
        status
      }}</small>
      <small>普通投稿{{ uploads ? '已开' : '已关' }}</small>
      <small>额度提醒{{ enabled ? '已开' : '已关' }}</small>
    </summary>
    <div v-for="f in data.feeds" :key="f.label" class="feed">
      <div>
        {{ f.label }} <small>每 {{ f.minutes }} 分钟</small>
      </div>
      <small>{{
        f.busy ? '检查中…' : f.checked ? '上次成功 ' + videoTime(f.checked) : '等待首次同步'
      }}</small>
      <small v-if="f.error" class="caution">{{ f.error }} · {{ videoTime(f.due) }} 重试</small>
    </div>
    <small v-if="error || data.warning" role="alert" class="caution">{{ error || data.warning }}</small>
    <div class="between">
      <small
        >北京时间 ·
        托盘运行时继续检查。首次同步静默。普通投稿和额度线索可分别开关，同一额度事件只提醒一次。
        <template v-if="data.last_alert">上次提交提醒 {{ videoTime(data.last_alert) }}。</template>
      </small>
      <button class="ctrl" :disabled="working" @click="test">测试通知</button>
    </div>
    <small role="status">{{ result }}</small>
  </details>
</template>
<style scoped>
.subscriptions {
  margin: 12px 0 18px;
  border: 1px solid var(--line);
  border-radius: 12px;
  padding: 0 16px;
}
summary {
  cursor: pointer;
  padding: 13px 0;
}
summary small,
.feed div small {
  margin-left: 12px;
}
.feed {
  border-top: 1px solid var(--line);
  display: flex;
  flex-wrap: wrap;
  justify-content: space-between;
  align-items: center;
  gap: 6px 12px;
  padding: 10px 0;
}
.feed .caution {
  flex-basis: 100%;
}
.between {
  padding: 10px 0 14px;
}
[role='status']:not(:empty) {
  display: block;
  padding-bottom: 12px;
}
</style>

<script setup lang="ts">
import { computed, ref } from 'vue'
import type { BriefController } from './useBrief'
import { dayInChina, validate } from './brief'
import { ic } from './art'
import EvidenceList from './EvidenceList.vue'
const props = defineProps<{ brief: BriefController; refreshing: boolean }>()
defineEmits<{ view: [] }>()
const credential = ref(''),
  showKey = ref(!props.brief.configured),
  removing = ref(false)
const text = ref(props.brief.plan.topics.join('\n')),
  budget = ref(props.brief.plan.budget),
  auto = ref(props.brief.plan.auto),
  notify = ref(props.brief.plan.notify)
const next = computed(() => ({
  topics: [
    ...new Set(
      text.value
        .split('\n')
        .map((t) => t.trim())
        .filter(Boolean),
    ),
  ],
  budget: budget.value,
  auto: auto.value,
  notify: notify.value && auto.value,
}))
const issue = computed(() => validate(next.value))
const changed = computed(
  () => !!credential.value || JSON.stringify(next.value) !== JSON.stringify(props.brief.plan),
)
async function save(remove = false) {
  const key = credential.value.trim()
  credential.value = ''
  removing.value = false
  if (await props.brief.update(next.value, key, remove)) {
    showKey.value = remove
    if (remove) {
      auto.value = false
      notify.value = false
    }
    text.value = props.brief.plan.topics.join('\n')
  }
}
const total = computed(() =>
  props.brief.usage?.month === dayInChina(Date.now()).slice(0, 7) ? props.brief.usage : undefined,
)
</script>
<template>
  <div class="ds">
    <div class="between">
      <h2>DeepSeek Flash</h2>
      <small>{{ brief.configured ? '密钥已保存在本机' : '尚未连接' }}</small>
    </div>
    <p>只发送关注主题和公开 AI 消息。校园公文、阅读记录和收藏不参与分析。</p>
    <fieldset :disabled="brief.busy">
      <div v-if="brief.configured" class="row">
        <template v-if="!removing"
          ><button
            class="ctrl"
            @click="() => { showKey = !showKey; credential = '' }"
          >
            {{ showKey ? '取消更换' : '更换密钥' }}</button
          ><button class="plain" @click="removing = true">移除密钥</button></template
        >
        <template v-else
          ><span>同时关闭自动生成？</span><button class="ctrl" @click="save(true)">确认移除</button
          ><button class="plain" @click="removing = false">取消</button></template
        >
      </div>
      <label v-if="showKey"
        >API Key<input
          type="password"
          name="tern-ds-key"
          autocomplete="off"
          spellcheck="false"
          maxlength="256"
          v-model="credential"
          placeholder="保存在 Windows 凭据管理器"
      /></label>
      <label
        >持续关注 <small>每行 1 个主题，最多 3 行</small>
        <textarea v-model="text" rows="3" maxlength="242" placeholder="留空只整理现有公开情报，不联网搜索" />
      </label>
      <div class="between">
        <label class="row"
          >每月预算（元）<input type="number" min="1" max="100" step="1" v-model.number="budget"
        /></label>
        <small>本月估算 {{ brief.usage ? `¥${(total?.spent ?? 0).toFixed(3)}` : '暂不可用' }}</small>
      </div>
      <small
        >搜索 {{ total?.searches ?? 0 }} 次 · 分析 {{ total?.analyses ?? 0 }} 次 ·
        仅计本机，实际以平台账单为准。</small
      >
      <label class="between">每天 08:30 自动生成<input type="checkbox" v-model="auto" /></label>
      <small>北京时间，需 Tern 运行。错过后当天补一次；手动生成也算当天一次。</small>
      <label v-if="auto && next.topics.length" class="between"
        >有新的高分搜索线索时提醒<input type="checkbox" v-model="notify"
      /></label>
      <div v-if="issue" class="caution" role="alert">{{ issue }}</div>
      <div class="between">
        <small>{{ auto ? '保存后允许自动调用，可能产生费用' : '仅保存不会调用 API' }}</small
        ><button
          class="ctrl"
          :disabled="!changed || !!issue || (!brief.configured && !credential.trim())"
          @click="save()"
        >
          保存设置
        </button>
      </div>
    </fieldset>
    <div class="action">
      <p v-if="brief.error || brief.edition?.warning" role="alert" class="caution">
        {{ brief.error || brief.edition?.warning }}
      </p>
      <small>每次最多 {{ next.topics.length }} 次搜索，再批量整理。手动生成会使用 API 余额。</small>
      <div class="between">
        <button v-if="brief.edition" class="plain" @click="$emit('view')">
          {{ brief.stamp }} · 查看晨报<i v-html="ic('right', 16)" /></button
        ><span v-else />
        <button
          class="solid run-brief"
          :disabled="brief.busy || refreshing || !brief.configured || changed || !!issue"
          @click="brief.run()"
        >
          {{ brief.busy ? '处理中…' : refreshing ? '读取来源中…' : '立即生成' }}
        </button>
      </div>
      <details v-if="brief.usage?.cached?.length" class="space cached-leads">
        <summary>查看本机搜索线索 · 不调用 API</summary>
        <section v-for="[topic,at,items] in brief.usage.cached" :key="topic+at">
          <h3 class="space">{{topic}} · {{items.length}} 条</h3>
          <EvidenceList :sources="items" :created="new Date(at*1000).toISOString()" />
        </section>
      </details>
    </div>
  </div>
</template>
<style scoped>
.cached-leads {overflow-wrap:anywhere}
.cached-leads summary {cursor:pointer;font-weight:600}
.ds fieldset {
  margin: 0;
  padding: 0;
  border: 0;
  display: grid;
  gap: 13px;
  min-width: 0;
}
.ds p {
  margin: 8px 0 16px;
  font-size: 14px;
  color: var(--sub);
}
.ds small {
  font-weight: 400;
  font-size: 12px;
  color: var(--sub);
}
.ds input:not([type='checkbox']),
.ds textarea {
  display: block;
  width: 100%;
  padding: 9px 12px;
  border: 1px solid var(--line);
  background: var(--rail);
  border-radius: 8px;
  margin-top: 7px;
  resize: vertical;
  line-height: 1.6;
}
.ds input[type='number'] {
  width: 75px;
  margin: 0;
}
.ds input[type='checkbox'] {
  width: 17px;
  height: 17px;
  accent-color: var(--ink);
  cursor: pointer;
}
.ds input:focus-visible,
.ds textarea:focus-visible {
  outline: 2px solid var(--sub);
}
.ds label small {
  margin-left: 8px;
}
.action {
  margin-top: 15px;
  border-top: 1px solid var(--line);
  padding-top: 14px;
}
.action .between {
  margin-top: 10px;
}
.action p.caution {
  color: var(--accent);
}
</style>
<style>
.digest-bar,
.digest-entry {
  width: 100%;
  padding: 15px 18px;
  background: var(--rail);
  border: 1px solid var(--line);
  border-radius: 12px;
  margin: 18px 0;
}
.digest-bar small {
  display: block;
  margin-top: 4px;
  color: var(--sub);
}
.digest-entry {
  margin-top: 0;
}
.digest-entry:hover {
  background: var(--hover);
}
.digest-entry span {
  font-size: 13px;
  color: var(--sub);
}
</style>

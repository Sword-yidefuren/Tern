<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import type { dailyTip } from './tips'
import { ic } from './art'
const props = defineProps<{ tip: ReturnType<typeof dailyTip>; saved: boolean; archive?: boolean }>()
defineEmits<{ toggle: [] }>()
const tip = computed(() => props.tip)
const feedback = ref(''),
  box = ref<HTMLTextAreaElement>()
watch(
  () => tip.value.title,
  () => {
    feedback.value = ''
  },
)
async function copy() {
  try {
    await navigator.clipboard.writeText(tip.value.prompt)
    feedback.value = '已复制'
  } catch {
    const details = box.value?.closest('details')
    if (details) details.open = true
    box.value?.focus()
    box.value?.select()
    feedback.value = '已选中，请按 Ctrl+C'
  }
}
</script>
<template>
  <section class="tip" aria-label="今日一招">
    <div class="between">
      <h3>{{archive?'技巧收藏':'今日一招'}}</h3>
      <button class="ctrl save-tip" :aria-pressed="saved" :title="saved?'取消收藏':'收藏这一招'" @click="$emit('toggle')">
        <i v-html="ic('save',16,saved)"/>{{saved?'已收藏':'收藏'}}
      </button>
    </div>
    <slot name="path" />
    <h4>{{ tip.title }}</h4>
    <p>{{ tip.scene }}</p>
    <ol>
      <li>{{ tip.first }}</li>
      <li>{{ tip.second }}</li>
    </ol>
    <details :key="tip.title">
      <summary>查看提示词</summary>
      <textarea ref="box" aria-label="提示词" readonly rows="5" :value="tip.prompt" />
    </details>
    <div class="actions">
      <button class="ctrl" @click="copy"><i v-html="ic('copy', 16)" />复制提示词</button>
      <slot name="actions" />
    </div>
    <small v-if="feedback" role="status">{{ feedback }}</small>
    <slot />
  </section>
</template>
<style scoped>
.tip .save-tip {margin:0}
.tip {
  padding: 19px 0 21px;
  border-bottom: 1px solid var(--line);
  line-height: 1.65;
}
.tip h3 {
  font-size: 14px;
}
.tip h4 {
  font-size: 18px;
  margin: 12px 0 4px;
  line-height: 1.5;
}
.tip small,
.tip p,
.tip ol {
  color: var(--sub);
}
.tip p,
.tip ol,
.tip details {
  font-size: 14px;
}
.tip ol {
  margin: 12px 0;
  padding-left: 1.45em;
  list-style: decimal;
}
.tip summary {
  cursor: pointer;
  width: max-content;
}
.tip textarea {
  display: block;
  width: 100%;
  font: inherit;
  color: var(--ink);
  background: var(--rail);
  padding: 10px;
  border-radius: 8px;
  border: 1px solid var(--line);
  resize: vertical;
  margin: 8px 0;
}
.actions { display:flex; gap:8px; flex-wrap:wrap; margin-top:14px }
</style>

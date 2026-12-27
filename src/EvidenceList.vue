<script setup lang="ts">
import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import type { Evidence } from './brief'
import { errorText } from './desktop'
import { ic } from './art'
defineProps<{ sources: Evidence[]; created: string }>()
const target = ref(''),
  error = ref('')
function host(url: string) {
  try {
    return new URL(url).hostname
  } catch {
    return '地址无效'
  }
}
async function open(url: string) {
  error.value = ''
  try {
    await invoke('open_web', { url })
    target.value = ''
  } catch (e) {
    error.value = errorText(e)
  }
}
</script>
<template>
  <section class="evidence">
    <h3>核对来源</h3>
    <small>整理于 {{ new Date(created).toLocaleString('zh-CN') }} · 以下为原始资料摘录</small>
    <article v-for="(s, index) in sources" :key="index">
      <small
        >{{
          s.kind === 'official' ? '官方原文' : s.kind === 'search' ? '搜索线索 · 待确认' : '社区线索 · 待确认'
        }}
        · {{ s.date || '发布时间未知' }}</small
      >
      <button
        @click="() => { target = s.url; error = '' }"
      >
        {{ s.title }} <i v-html="ic('ext', 16)" />
      </button>
      <small>{{ host(s.url) }}</small>
      <p v-if="s.summary">{{ s.summary }}</p>
      <div class="info" v-if="target === s.url">
        将在外部浏览器打开，请核实域名。
        <p>{{ s.url }}</p>
        <div class="row">
          <button class="ctrl" @click="open(s.url)">打开原文</button
          ><button class="plain" @click="target = ''">取消</button>
        </div>
        <p role="alert" v-if="error">{{ error }}</p>
      </div>
    </article>
  </section>
</template>
<style scoped>
.evidence {
  margin: 24px 0;
  overflow-wrap: anywhere;
}
.evidence article {
  border-top: 1px solid var(--line);
  padding-top: 14px;
  margin-top: 14px;
}
.evidence button {
  display: block;
  text-align: left;
  font-weight: 600;
  margin: 6px 0;
  line-height: 1.55;
  overflow-wrap: anywhere;
  white-space: normal;
}
.evidence p {
  font-size: 14px;
  margin: 6px 0;
  line-height: 1.65;
  color: var(--sub);
}
</style>

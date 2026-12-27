<script setup lang="ts">
import { nextTick, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { ic } from './art'
import { errorText, native } from './desktop'

const props = defineProps<{ url: string }>()
const opening = ref(false)
const message = ref('')
const manual = ref<HTMLInputElement>()
const showUrl = ref(false)
let operation = 0

async function openOriginal() {
  if (opening.value) return
  if (!native) {
    window.open(props.url, '_blank', 'noopener,noreferrer')
    return
  }
  const id = ++operation
  opening.value = true
  message.value = '正在启动 Chrome…'
  try {
    await invoke('open_campus_original', { url: props.url })
    if (id === operation) message.value = '已请求 Chrome 打开原文。若未显示，可复制链接手动打开。'
  } catch (err) {
    if (id === operation) message.value = errorText(err)
  } finally {
    opening.value = false
  }
}

async function copyUrl() {
  const id = ++operation
  try {
    await navigator.clipboard.writeText(props.url)
    if (id === operation) {
      showUrl.value = false
      message.value = '已复制原文链接'
    }
  } catch {
    if (id !== operation) return
    showUrl.value = true
    message.value = '请按 Ctrl+C 复制下方链接'
    await nextTick()
    manual.value?.focus()
    manual.value?.select()
  }
}
</script>

<template>
  <div class="source-actions">
    <button class="solid source" :disabled="opening" @click="openOriginal">
      {{ native ? '用 Chrome 打开原文' : '打开学校原文' }}<i v-html="ic('ext')" />
    </button>
    <button class="ctrl copy-source" @click="copyUrl">复制链接</button>
  </div>
  <p v-if="message" class="source-feedback" role="status">{{ message }}</p>
  <input v-if="showUrl" ref="manual" class="source-url" aria-label="学校原文链接" readonly :value="url" />
</template>

<style scoped>
.source-actions { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; margin: 36px 0 16px; }
.source-actions button { font-size: 15px; font-weight: 600; padding: 11px 16px; }
.source-feedback { margin-bottom: 12px; font-size: 14px; color: var(--sub); }
.source-url { width: 100%; margin-bottom: 14px; user-select: text; }
@media (max-height: 650px) {
  .source-actions { margin-top: 20px; }
}
</style>

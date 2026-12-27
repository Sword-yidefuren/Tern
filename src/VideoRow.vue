<script setup lang="ts">
import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { videoDuration, videoTime, videoUrl, type VideoPost } from './bili'
import { errorText } from './desktop'
import { ic } from './art'

const props = defineProps<{ video: VideoPost; seen?: boolean }>()
const emit = defineEmits<{ opened: [] }>()
type Chapter = { start: number; title: string }
const chapters = ref<Chapter[]>(),
  expanded = ref(false),
  loading = ref(false),
  chapterError = ref('')
const opening = ref(false),
  error = ref(''),
  fallback = ref('')
async function toggle() {
  if (loading.value) return
  expanded.value = !expanded.value
  if (!expanded.value || chapters.value) return
  loading.value = true
  chapterError.value = ''
  try {
    chapters.value = await invoke<Chapter[]>('bili_chapters', { bv: props.video.bv })
  } catch (e) {
    chapterError.value = errorText(e)
    expanded.value = false
  } finally {
    loading.value = false
  }
}
async function openVideo(start?: number) {
  if (opening.value) return
  opening.value = true
  error.value = ''
  const url = videoUrl(props.video.bv, start)
  try {
    await invoke('open_reference', { url })
    emit('opened')
  } catch (e) {
    error.value = errorText(e)
    fallback.value = url
  } finally {
    opening.value = false
  }
}
</script>
<template>
  <article class="video-post" :class="{ seen }">
    <button class="video-title" :disabled="opening" @click="openVideo()">
      <span class="signal" v-if="video.reset">额度线索 · 待核实</span>{{ video.title }}
    </button>
    <small class="meta-line"
      >{{ video.source }} · {{ videoTime(video.published)
      }}<template v-if="video.duration"> · {{ videoDuration(video.duration) }}</template></small
    >
    <div class="actions">
      <button class="open" :disabled="opening" @click="openVideo()">
        {{ opening ? '正在打开…' : '打开 B 站' }}<i v-html="ic('ext', 14)" />
      </button>
      <button class="toggle" :aria-expanded="expanded" :disabled="loading" @click="toggle">
        {{ loading ? '读取中…' : chapterError ? '重试章节' : expanded ? '收起章节' : '查看章节' }}
      </button>
    </div>
    <small role="status" v-if="chapterError">{{ chapterError }}</small>
    <div class="chapter-list" v-if="expanded && chapters">
      <small v-if="!chapters.length">该视频暂无公开章节</small>
      <button v-for="ch in chapters" :key="ch.start" :disabled="opening" @click="openVideo(ch.start)">
        <span class="tabular">{{ videoDuration(ch.start) }}</span><span>{{ ch.title }}</span>
      </button>
    </div>
    <div v-if="error" role="alert">
      <small>{{ error }}</small>
      <input
        aria-label="原视频链接，可复制"
        readonly
        :value="fallback"
        @click="($event.target as HTMLInputElement).select()"
      />
    </div>
  </article>
</template>
<style scoped>
.video-post {
  padding: 14px 0 11px;
  overflow-wrap: anywhere;
}
.video-post + .video-post {
  border-top: 1px solid var(--line);
}
.video-title {
  display: block;
  text-align: left;
  font-size: 15px;
  font-weight: 600;
  line-height: 1.6;
  border-radius: 4px;
  width: 100%;
}
.seen .video-title {
  font-weight: 400;
  color: var(--sub);
}
.video-title:hover,
.actions button:hover {
  color: var(--accent);
}
.signal {
  display: inline-block;
  border-radius: 5px;
  background: color-mix(in srgb, var(--accent) 10%, transparent);
  color: var(--accent);
  font-size: 12px;
  padding: 1px 6px;
  vertical-align: 1px;
  margin-right: 7px;
}
.meta-line {
  display: block;
  margin-top: 5px;
  color: var(--sub);
  font-size: 12.5px;
}
.actions {
  display: flex;
  align-items: center;
  gap: 18px;
  margin-top: 4px;
}
.actions button {
  padding: 4px 0;
  gap: 4px;
  font-size: 13px;
  border-radius: 3px;
}
.open {
  font-weight: 550;
}
.toggle {
  color: var(--sub);
}
.chapter-list {
  padding: 6px;
  border-radius: 10px;
  background: var(--rail);
  margin: 6px 0;
}
.chapter-list button {
  display: flex;
  align-items: baseline;
  justify-content: flex-start;
  width: 100%;
  text-align: left;
  padding: 6px 8px;
  font-size: 13px;
}
.chapter-list button:hover {
  background: var(--sel);
}
.tabular {
  color: var(--sub);
  flex-shrink: 0;
}
input {
  padding: 6px;
  background: var(--chip);
  width: 100%;
  border-radius: 6px;
}
</style>

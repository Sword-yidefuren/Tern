<script setup lang="ts">
import { ic } from './art'
import { pages } from './catalog'
defineProps<{
  channel: 'news' | 'campus'
  status: string
  more: string
  busy: boolean
  failed?: boolean
  ok?: boolean
}>()
defineEmits<{ refresh: []; more: [] }>()
</script>
<template>
  <section :class="['morning-column', channel]" :aria-label="pages[channel]">
    <div class="between">
      <h2 class="row"><i v-html="ic(channel, 23)" />{{ pages[channel] }}</h2>
      <div class="row">
        <slot name="tools" />
        <button
          class="icon"
          :class="{ spin: busy }"
          :title="`刷新${pages[channel]}`"
          :disabled="busy"
          @click="$emit('refresh')"
          v-html="ic('refresh', 21)"
        />
      </div>
    </div>
    <p class="source-status" role="status" :class="{ caution: failed, received: ok && !failed }">
      {{ status }}
    </p>
    <slot />
    <button v-if="more" class="show-all" @click="$emit('more')">
      {{ more }}<i v-html="ic('right', 17)" />
    </button>
  </section>
</template>

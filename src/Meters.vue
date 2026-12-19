<script setup lang="ts">
import {eta,pct,type Group} from './usage'
defineProps<{group:Group;now:number;old:boolean}>()
</script>
<template><div class="meters" :class="{old}"><div class="metric" v-for="(w,i) in [group.short,group.week]" :key="i">
<span>{{ i?'每周':'5 小时' }}{{old?'上次':'剩余'}}</span><strong>{{w?pct(w.remaining):'—'}}<em v-if="w">%</em></strong>
<div class="meter"><i v-if="w" :style="{width:w.remaining+'%'}"></i></div>
<small>{{!w?'窗口未提供':old?'非实时数据':eta(w.reset,now)}}</small></div></div></template>

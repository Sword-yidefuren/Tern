<script setup lang="ts">
import {computed,onMounted,nextTick,ref,watch,watchEffect} from 'vue'
import {listen} from '@tauri-apps/api/event'
import {invoke} from '@tauri-apps/api/core'
import {isPermissionGranted,requestPermission,sendNotification} from '@tauri-apps/plugin-notification'
import {ic,bird,art} from './art'
import {stories,pages} from './catalog'
import {native,frame,now,statusError,errorText,start,closeMode,link,quit} from './desktop'
import day from './day.jpg'
import night from './night.jpg'

const appVersion=__APP_VERSION__
function pref<T>(key:string,init:T){
 const state=ref<T>(init)
 try{const value=JSON.parse(localStorage.getItem(key)??'null');if(value!=null&&typeof value===typeof init&&Array.isArray(value)===Array.isArray(init))state.value=value}catch{}
 watch(state,v=>{try{localStorage.setItem(key,JSON.stringify(v))}catch{statusError.value='设置保存失败，请检查本地存储'}},{deep:true})
 return state
}
const theme=pref('theme','system'),hide=pref('tray',true),reduced=pref('reduced',false),slim=pref('collapsed',false),saved=pref<string[]>('saved',[]),read=pref<number[]>('read',[]),newsPush=pref('news-push',true),newsSeen=pref<string[]>('news-seen',[])
const os=matchMedia('(prefers-color-scheme:dark)'),darkSystem=ref(os.matches),dark=computed(()=>theme.value==='system'?darkSystem.value:theme.value==='dark')
os.onchange=()=>darkSystem.value=os.matches
const small=matchMedia('(max-width:760px)'),opened=ref(false),maxed=ref(false),splash=ref(true),splashOut=ref(false)
small.onchange=()=>opened.value=false
watchEffect(()=>{document.documentElement.dataset.mode=dark.value?'dark':'light';document.body.classList.toggle('slim',slim.value);document.body.classList.toggle('opened',opened.value);document.body.classList.toggle('still',reduced.value);document.body.classList.toggle('native',native)})
watch(hide,v=>closeMode(v))
function toggleTheme(){theme.value=dark.value?'light':'dark'}
function collapse(){if(small.matches)opened.value=!opened.value;else slim.value=!slim.value}
function intro(){splash.value=true;splashOut.value=false;setTimeout(()=>{splashOut.value=true;setTimeout(()=>splash.value=false,350)},reduced.value||matchMedia('(prefers-reduced-motion: reduce)').matches?80:730)}
type Page=keyof typeof pages
type Panel='search'|'article'|'settings'|'reset'
const names:Record<Panel,string>={search:'搜索',article:'情报详情',settings:'设置',reset:'清空阅读记录'}
const page=ref<Page>('home'),panel=ref<Panel>('settings'),filter=ref('全部'),dlg=ref<HTMLDialogElement>(),idx=ref(0),query=ref(''),error=ref(''),note=ref('')
const navs=Object.keys(pages) as Page[],filters=computed(()=>page.value==='news'?['全部','未读','模型动态','额度变化','地区政策','社区线索']:[])
const sub=computed(()=>({home:'官方消息和社区线索，先看懂，再决定要不要点开。',news:'公开来源集中整理，社区内容明确标记待确认。',save:'保存你以后还想再看的情报。'})[page.value])
const date=computed(()=>new Date(now.value*1000)),greeting=computed(()=>{const h=date.value.getHours();return h<5?'夜深了':h<11?'早上好':h<14?'中午好':h<18?'下午好':'晚上好'})
const stamp=(t:number)=>new Date(t*1000).toLocaleString('zh-CN',{month:'numeric',day:'numeric',hour:'2-digit',minute:'2-digit',hour12:false})
type NewsItem={title:string;source:string;category:string;kind:'official'|'community';date:string;summary:string;plain:string;impact:string;url:string}
const liveNews=ref<NewsItem[]>([]),newsBusy=ref(false),newsError=ref('')
function quotaNews(item:NewsItem){return /额度|重置|用量|限额|quota|limit|reset|usage/i.test(`${item.title} ${item.summary} ${item.plain}`)}
async function pushQuotaNews(items:NewsItem[],initial=false){
 const keys=items.map(item=>`${item.url}|${item.title}`),previous=new Set(newsSeen.value),fresh=items.filter(item=>!previous.has(`${item.url}|${item.title}`)&&quotaNews(item))
 newsSeen.value=Array.from(new Set([...newsSeen.value,...keys])).slice(-240)
 if(initial||!newsPush.value||!fresh.length||!native)return
 let granted=await isPermissionGranted()
 if(!granted){const permission=await requestPermission();granted=permission==='granted'}
 if(!granted)return
 const item=fresh[0],extra=fresh.length>1?`，还有 ${fresh.length-1} 条相关消息`:''
 await sendNotification({title:'Tern · 额度更新线索',body:`${item.title}${extra}\n${item.plain}`})
}
async function pollNews(initial=false){
 if(!native||newsBusy.value)return
 try{const items=await invoke<NewsItem[]>('fetch_news');liveNews.value=items;await pushQuotaNews(items,initial)}catch{}
}
async function updateNews(){
 if(!native){toast('请在 Windows 应用中更新情报');return}
 if(newsBusy.value)return
 newsBusy.value=true;newsError.value=''
 try{liveNews.value=await invoke<NewsItem[]>('fetch_news');await pushQuotaNews(liveNews.value);toast(`已更新 ${liveNews.value.length} 条情报`)}
 catch(e){newsError.value=errorText(e);toast('情报源暂时不可用')}
 finally{newsBusy.value=false}
}
const unread=computed(()=>stories.filter((_,i)=>!read.value.includes(i)).length)
const story=computed(()=>stories[idx.value])
const meta=(s:string[])=>[s[1],s[2],s[3]].join('  ·  ')
const list=computed(()=>{
 const f=filter.value
 if(page.value==='save')return saved.value.slice().reverse().filter(k=>/^a\d+$/.test(k)&&stories[+k.slice(1)])
 return stories.flatMap((s,i)=>page.value==='home'?(i<3?['a'+i]:[]):(f==='全部'||(f==='未读'&&!read.value.includes(i))||(f===s[2]))?['a'+i]:[])
})
const hits=computed(()=>stories.map((s,i)=>({i,title:s[0],tag:'情报',text:s.slice(0,7).join(' ')})).filter(r=>(r.text+r.tag).toLowerCase().includes(query.value.toLowerCase().trim())))
let toastTimer:number
function toast(t:string){clearTimeout(toastTimer);note.value=t;toastTimer=window.setTimeout(()=>note.value='',2100)}
function fav(k:string){const selected=saved.value.includes(k);saved.value=selected?saved.value.filter(x=>x!==k):[...saved.value,k];toast(selected?'已取消收藏':'已加入我的收藏')}
function go(to:Page){dlg.value?.close();opened.value=false;filter.value='全部';page.value=to;window.scrollTo(0,0)}
async function pop(type:Panel,i=0){opened.value=false;error.value='';note.value='';panel.value=type;idx.value=i;if(type==='article'&&!read.value.includes(i))read.value.push(i);if(type==='search')query.value='';await nextTick();if(!dlg.value)return;if(!dlg.value.open)dlg.value.showModal();dlg.value.scrollTop=0;dlg.value.querySelector<HTMLElement>('input,textarea')?.focus()}
function outside(e:MouseEvent){const d=dlg.value;if(d&&e.target===d){const b=d.getBoundingClientRect();if(e.clientX<b.left||e.clientX>b.right||e.clientY<b.top||e.clientY>b.bottom)d.close()}}
function reset(){saved.value=[];read.value=[];go('home');toast('已清空收藏和已读记录')}
function keydown(e:KeyboardEvent){if(e.isComposing)return;if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==='k'){e.preventDefault();void pop('search')}if(e.key==='Escape')opened.value=false}
onMounted(async()=>{window.addEventListener('keydown',keydown);closeMode(hide.value);intro();void start();void pollNews(true);window.setInterval(()=>void pollNews(),15*60*1000);if(native)await listen('refresh-news',()=>void updateNews());const w=frame;if(w){await w.show();const update=async()=>maxed.value=await w.isMaximized();await update();await w.onResized(update)}})
</script>
<template>
 <div v-if="splash" id="splash" :class="{out:splashOut}" v-html="bird(74)"/><div id="veil" @click="collapse"/>
 <div v-if="frame" class="frame"><div class="drag" data-tauri-drag-region/><button title="最小化" aria-label="最小化" @click="frame.minimize()"><svg width="12" height="12"><path d="M1 6h10" stroke="currentColor"/></svg></button><button :title="maxed?'还原':'最大化'" :aria-label="maxed?'还原':'最大化'" @click="frame.toggleMaximize()"><svg width="13" height="13" fill="none" stroke="currentColor"><path :d="maxed?'M3.5 3.5v-2h8v8h-2m-8-6h8v8h-8z':'M1.5 1.5h10v10h-10z'"/></svg></button><button :title="hide?'收到托盘':'退出'" class="exit" aria-label="关闭" @click="frame.close()" v-html="ic('close',17)"/></div>
 <aside id="side"><div class="between logo"><button class="word" aria-label="Tern 首页" @click="go('home')"><i v-html="bird(34)"/><span>Tern</span></button><button class="icon" title="展开或收起侧栏" @click="collapse" v-html="ic('side',18)"/></div><button class="nav search" @click="pop('search')" title="搜索 Ctrl+K"><i v-html="ic('search')"/><label>搜索</label><span class="key">Ctrl K</span></button><nav><button v-for="id in navs" :key="id" class="nav" :class="{on:page===id}" :title="pages[id]" :aria-current="page===id?'page':undefined" @click="go(id)"><i v-html="ic(id)"/><label>{{pages[id]}}</label><span class="count" v-if="id==='news'&&unread">{{unread}}</span></button></nav><div class="bottom"><button class="nav" title="设置" @click="pop('settings')"><i v-html="ic('setup')"/><label>设置</label></button><div class="profile row"><button class="spaceuser row" @click="pop('settings')"><span class="avatar">S</span><div><b>Sword</b><small>个人空间</small></div></button><button class="icon" title="切换外观" @click="toggleTheme" v-html="ic(dark?'sun':'moon')"/></div></div></aside>
 <main><div id="mobilebar" class="mobile between"><button title="菜单" class="icon" @click="collapse" v-html="ic('menu')"/><button class="word" @click="go('home')"><i v-html="bird(32)"/>Tern</button><button title="切换外观" class="icon" @click="toggleTheme" v-html="ic(dark?'sun':'moon')"/></div><div id="page" :key="page" class="appear"><header v-if="page==='home'" class="hero"><div class="land"><img :src="day" class="day" alt=""><img :src="night" class="night" alt=""></div><div class="wrap"><h1>{{greeting}}，Sword</h1><p>{{date.toLocaleDateString('zh-CN',{month:'long',day:'numeric',weekday:'long'})}}<span class="sep">·</span><span class="newinfo">{{unread?`有 ${unread} 条未读`:'精选已读完'}}</span></p></div></header><div class="wrap"><div v-if="page!=='home'" class="title"><h1>{{pages[page]}}</h1><p>{{sub}}</p></div><div v-if="statusError" class="info space">{{statusError}}</div><div v-if="page==='news'||page==='home'" class="between section"><small v-if="page==='news'">{{unread}} 条未读</small><span v-else>公开来源 · 手动更新</span><div class="row"><button class="plain small" :disabled="newsBusy" @click="updateNews">{{newsBusy?'更新中…':'更新情报'}}</button><button v-if="page==='news'" :disabled="unread===0" class="plain small" @click="read=stories.map((_,i)=>i)">全部已读</button></div></div><div v-if="(page==='home'||page==='news')&&liveNews.length" class="live-news"><div class="section"><h2>刚刚更新</h2></div><button v-for="item in liveNews" :key="item.url+item.title" class="live-item" @click="link(item.url)"><div class="between"><h3>{{item.title}} <span v-if="item.kind==='community'" class="badge community-badge">社区线索 · 待确认</span></h3><i v-html="ic('ext',15)"/></div><div class="meta">{{item.source}} · {{item.category}}{{item.date?` · ${item.date}`:''}}</div><p class="plain-line"><b>人话</b>{{item.plain}}</p><p class="impact-line"><b>对你</b>{{item.impact}}</p><details><summary>查看原文摘要</summary><p>{{item.summary||'打开来源查看完整内容。'}}</p></details></button></div><div v-if="page==='news'&&newsError" class="info news-error">{{newsError}} 内置情报仍然可用。</div><div v-if="filters.length" class="filters"><button class="filter" v-for="v in filters" :key="v" :class="{on:v===filter}" @click="filter=v">{{v}}</button></div><div :class="{brief:page==='home'}"><div v-if="page==='home'" class="section between"><h2>情报精选</h2><button class="more" @click="go('news')">查看全部 <i v-html="ic('arrow',16)"/></button></div><div v-for="k of list" :key="k" class="story"><button class="read" @click="pop('article',+k.slice(1))"><div class="thumb" v-html="art(+k.slice(1))"/><div class="flex"><h3><span class="unread" v-if="!read.includes(+k.slice(1))"/>{{stories[+k.slice(1)][0]}}</h3><div class="meta">{{meta(stories[+k.slice(1)])}}</div></div></button><button class="icon" :title="saved.includes(k)?'取消收藏':'收藏'" @click="fav(k)" v-html="ic('save',18,saved.includes(k))"/></div><div v-if="!list.length" class="empty"><i v-html="ic('book',31)"/><h3>{{page==='save'?'还没有收藏':'没有未读情报'}}</h3><button class="ctrl" @click="go('news')">浏览全部情报</button></div></div></div></div></main>
 <dialog ref="dlg" :aria-label="names[panel]" @click="outside" @close="note=''"> <div class="between dtop"><b>{{names[panel]}}</b><button class="icon" title="关闭" @click="dlg?.close()" v-html="ic('close',20)"/></div><div class="dmain" :key="panel"><template v-if="panel==='settings'"><h3>外观</h3><div class="filters"><button v-for="(n,i) in ['跟随系统','浅色','深色']" :key="n" class="filter" :class="{on:theme===['system','light','dark'][i]}" @click="theme=['system','light','dark'][i]">{{n}}</button></div><div class="between detail">减少动效<button class="switch" role="switch" aria-label="减少动效" :aria-checked="reduced" @click="reduced=!reduced"><i/></button></div><div v-if="native" class="between detail">关闭窗口时收到托盘<button class="switch" role="switch" aria-label="关闭窗口时收到托盘" :aria-checked="hide" @click="hide=!hide"><i/></button></div><div v-if="native" class="between detail">额度刷新消息提醒<button class="switch" role="switch" aria-label="额度刷新消息提醒" :aria-checked="newsPush" @click="newsPush=!newsPush"><i/></button></div><div class="between detail">启动画面<button class="ctrl" @click="dlg?.close();intro()">重新播放</button></div><div class="between detail">阅读记录与收藏<button class="ctrl" @click="pop('reset')">清空</button></div><div class="info">Tern · {{appVersion}}<br>只做 AI 情报。提醒只检查公开来源，不读取账号、不执行模型任务。提醒默认每 15 分钟检查一次，关闭 Tern 后不会在后台运行。</div><button v-if="native" class="plain space" @click="quit">退出 Tern</button></template><template v-else-if="panel==='reset'"><p>清空本机所有收藏和已读记录？</p><div class="between"><button class="ctrl" @click="pop('settings')">返回</button><button class="solid" @click="reset">确认清空</button></div></template><template v-else-if="panel==='article'"><div class="articleart" v-html="art(idx)"/><h2>{{story[0]}}</h2><small>{{meta(story)}}</small><div class="info"><h3>先说结论</h3>{{story[4]}}</div><p><b>具体变化</b><br>{{story[5]}}</p><div class="info"><h3>对你的影响</h3>{{story[6]}}</div><div class="between space"><button class="ctrl" @click="link(story[7])">阅读原文 <i v-html="ic('ext',16)"/></button><button class="icon" title="收藏或取消收藏" @click="fav('a'+idx)" v-html="ic('save',18,saved.includes('a'+idx))"/></div></template><template v-else><input v-model="query" class="field" placeholder="搜索情报…" @keydown.enter.prevent="hits.length&&pop('article',hits[0].i)"><div class="results"><button class="result" v-for="r in hits" :key="r.i" @click="pop('article',r.i)">{{r.title}}<small>{{r.tag}}</small></button><p v-if="!hits.length">没有匹配的内容。</p></div></template><p v-if="error" class="accent" role="alert">{{error}}</p></div><div v-if="note" class="notice" role="status">{{note}}</div></dialog><div v-if="note" id="toast" class="show" role="status">{{note}}</div>
</template>

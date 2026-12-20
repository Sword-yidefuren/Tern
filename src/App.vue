<script setup lang="ts">
import {computed, onMounted, nextTick, ref, watch, watchEffect} from 'vue'
import {ic,bird,logo,art} from './art'
import {stories,models,resources,pages,demos} from './catalog'
import {native,frame,now,slots,statusError,errorText,start,closeMode,link,quit,selectExe,consent,forget,refreshAll} from './desktop'
import {invoke} from '@tauri-apps/api/core'
import {isPermissionGranted,requestPermission,sendNotification} from '@tauri-apps/plugin-notification'
import {providers,stale,label,summary,pickModel} from './usage'
import Meters from './Meters.vue'
import day from './day.jpg'
import night from './night.jpg'

const appVersion = __APP_VERSION__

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
type Panel='search'|'article'|'resource'|'model'|'detail'|'settings'|'choose'|'answer'|'forget'|'reset'|'connect'
const names:Record<Panel,string>={search:'搜索',article:'情报中心',resource:'工具箱',model:'模型图鉴',detail:'订阅额度',settings:'设置',choose:'模型建议 · 预览',answer:'推荐结果 · 预览',forget:'断开连接',reset:'清空阅读记录',connect:'确认连接'}
const page=ref<Page>('home'),panel=ref<Panel>('settings'),filter=ref('全部'),dlg=ref<HTMLDialogElement>(),idx=ref(0),query=ref(''),task=ref(''),mode=ref('均衡'),error=ref(''),note=ref(''),pending=ref(false)
const navs=Object.keys(pages) as Page[],filters=computed(()=>({home:[],news:['全部','未读','模型动态','额度变化','地区政策'],models:['全部','ChatGPT','Antigravity'],quota:[],tools:['全部','提示词','Skill','插件','前沿观察'],save:[]})[page.value])
const sub=computed(()=>({home:'',quota:'5 小时和每周额度分开显示，分别按官方返回的时间重置。',models:'模型能力与消耗为定性参考，以客户端实际可选项为准。',news:'官方来源 + 社区线索手动更新 · 社区内容标记待确认。',tools:'适合下一次任务的工具、提示词和阅读。',save:'保存在这台电脑，方便下次接着看。'})[page.value])
const date=computed(()=>new Date(now.value*1000)),greeting=computed(()=>{const h=date.value.getHours();return h<5?'夜深了':h<11?'早上好':h<14?'中午好':h<18?'下午好':'晚上好'})
const stamp=(t:number)=>new Date(t*1000).toLocaleString('zh-CN',{month:'numeric',day:'numeric',hour:'2-digit',minute:'2-digit',hour12:false})
type NewsItem={title:string;source:string;category:string;kind:'official'|'community';date:string;summary:string;plain:string;impact:string;url:string}
const liveNews=ref<NewsItem[]>([]),newsBusy=ref(false),newsError=ref('')
function quotaNews(item:NewsItem){return /额度|重置|用量|quota|limit|reset|usage/i.test(`${item.title} ${item.summary} ${item.plain}`)}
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
async function pollQuotaNews(initial=false){
 if(!native||newsBusy.value)return
 try{const items=await invoke<NewsItem[]>('fetch_news');liveNews.value=items;await pushQuotaNews(items,initial)}catch{}
}
async function updateNews(){
 if(!native){toast('请在 Windows 应用中更新情报');return}
 if(newsBusy.value)return
 newsBusy.value=true;newsError.value=''
 try{liveNews.value=await invoke<NewsItem[]>('fetch_news');await pushQuotaNews(liveNews.value);toast(`已更新 ${liveNews.value.length} 条官方与社区线索`)}
 catch(e){newsError.value=errorText(e);toast('情报源暂时不可用')}
 finally{newsBusy.value=false}
}
const unread=computed(()=>stories.filter((_,i)=>!read.value.includes(i)).length)
const primary=computed(()=>slots[idx.value]),p=computed(()=>providers[idx.value]),story=computed(()=>stories[idx.value]),resource=computed(()=>resources[idx.value]),model=computed(()=>models[idx.value])
const busy=computed(()=>slots.some(s=>s.busy)),connected=computed(()=>slots.some(s=>s.enabled)),msg=computed(()=>{if(!native)return '浏览器预览';if(!connected.value)return '点击卡片连接';if(busy.value)return '正在查询';if(slots.some(s=>s.error||stale(s,now.value)))return '部分数据待确认';const t=slots.map(s=>s.checked).filter(Boolean);return t.length?`${stamp(Math.min(...t))} 更新`:'等待查询'})
const bucketNames=['5 小时','每周']
const meta=(s:string[])=>[s[1],s[2],s[3]].join('  ·  ')
const list=computed(()=>{
 const f=filter.value
 if(page.value==='save')return saved.value.slice().reverse().filter(k=>/^[ar]\d+$/.test(k)&&(k[0]==='a'?stories:resources)[+k.slice(1)])
 if(page.value==='tools')return resources.flatMap((r,i)=>f==='全部'||f===r[1]?['r'+i]:[])
 return stories.flatMap((s,i)=>page.value==='home'?(i<3?['a'+i]:[]):(f==='全部'||(f==='未读'&&!read.value.includes(i))||(f==='模型动态'&&i<2)||f===s[2]?['a'+i]:[]))
})
function content(k:string){return (k[0]==='a'?stories:resources)[+k.slice(1)]}
const hits=computed(()=>[...stories.map((s,i)=>({type:'article' as const,i,title:s[0],tag:'情报',text:s.slice(0,6).join(' ')})),...models.map((s,i)=>({type:'model' as const,i,title:s[0],tag:'模型',text:s.join(' ')})),...resources.map((s,i)=>({type:'resource' as const,i,title:s[0],tag:s[1],text:s.slice(0,3).join(' ')})),...providers.map((s,i)=>({type:'detail' as const,i,title:s.name,tag:'额度',text:s.name+' '+s.plan+' 额度 用量'}))].filter(r=>(r.text+r.tag).toLowerCase().includes(query.value.toLowerCase().trim())))
const choice=computed(()=>pickModel(task.value,mode.value,slots,now.value)),first=computed(()=>models[choice.value.i]),second=computed(()=>models[choice.value.alt]);
const key=computed(()=>(panel.value==='article'?'a':'r')+idx.value)
let toastTimer:number
function toast(t:string){clearTimeout(toastTimer);note.value=t;toastTimer=window.setTimeout(()=>note.value='',2100)}
function fav(k:string){const selected=saved.value.includes(k);saved.value=selected?saved.value.filter(x=>x!==k):[...saved.value,k];toast(selected?'已取消收藏':'已加入我的收藏')}
function go(to:Page){dlg.value?.close();opened.value=false;filter.value='全部';page.value=to;window.scrollTo(0,0)}
async function pop(type:Panel,i=0){
 opened.value=false;error.value='';note.value='';panel.value=type;idx.value=i;
 if(type==='article'&&!read.value.includes(i))read.value.push(i)
 if(type==='search')query.value=''
 await nextTick();if(!dlg.value)return;if(!dlg.value.open)dlg.value.showModal();dlg.value.scrollTop=0;
 dlg.value.querySelector<HTMLElement>('input,textarea')?.focus()
}
function outside(e:MouseEvent){const d=dlg.value;if(d&&e.target===d){const b=d.getBoundingClientRect();if(e.clientX<b.left||e.clientX>b.right||e.clientY<b.top||e.clientY>b.bottom)d.close()}}
async function exec(fn:()=>Promise<unknown>){if(pending.value)return;error.value='';pending.value=true;try{await fn()}catch(e){error.value=errorText(e)}finally{pending.value=false}}
function manage(connect:boolean){const i=idx.value;void exec(async()=>{if(connect)await consent(i);else await forget(i);if(dlg.value?.open&&idx.value===i&&(panel.value==='forget'||panel.value==='connect'))void pop('detail',i)})}
async function refresh(){if(!connected.value){void pop('detail',0);return}if(slots.every(s=>!s.enabled||s.busy||now.value-s.attempt<31)){toast('刚刚查询过，请稍后再试');return}await refreshAll();toast(slots.some(s=>s.error)?'有来源未更新，点开卡片查看原因':'额度已查询')}
function ask(){if(!task.value.trim()){void pop('choose');return}void pop('answer')}
async function copy(text:string){try{await navigator.clipboard.writeText(text);toast('已复制到剪贴板')}catch{error.value='复制失败，请手动选择文字复制。'}}
function reset(){saved.value=[];read.value=[];go('home');toast('已清空收藏和已读记录')}
function keydown(e:KeyboardEvent){if(e.isComposing)return;if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==='k'){e.preventDefault();void pop('search')}if(e.key==='Escape')opened.value=false}
onMounted(async()=>{window.addEventListener('keydown',keydown);closeMode(hide.value);intro();void start();void pollQuotaNews(true);window.setInterval(()=>void pollQuotaNews(),15*60*1000);const w=frame;if(w){await w.show();const update=async()=>maxed.value=await w.isMaximized();await update();await w.onResized(update)}})
</script>
<template>
 <div v-if="splash" id="splash" :class="{out:splashOut}" v-html="bird(74)"/>
 <div id="veil" @click="collapse"/>
 <div v-if="frame" class="frame"><div class="drag" data-tauri-drag-region></div><button title="最小化" aria-label="最小化" @click="frame.minimize()"><svg width="12" height="12"><path d="M1 6h10" stroke="currentColor"/></svg></button><button :title="maxed?'还原':'最大化'" :aria-label="maxed?'还原':'最大化'" @click="frame.toggleMaximize()"><svg width="13" height="13" fill="none" stroke="currentColor"><path :d="maxed?'M3.5 3.5v-2h8v8h-2m-8-6h8v8h-8z':'M1.5 1.5h10v10h-10z'"/></svg></button><button :title="hide?'收到托盘':'退出'" class="exit" aria-label="关闭" @click="frame.close()" v-html="ic('close',17)"/></div>
 <aside id="side">
  <div class="between logo"><button class="word" aria-label="Tern 首页" @click="go('home')"><i v-html="bird(34)"/><span>Tern</span></button><button class="icon" title="展开或收起侧栏" @click="collapse" v-html="ic('side',18)"/></div>
  <button class="nav search" @click="pop('search')" title="搜索 Ctrl+K"><i v-html="ic('search')"/><label>搜索</label><span class="key">Ctrl K</span></button>
  <nav><template v-for="id in navs" :key="id"><div v-if="id==='models'" class="sidegap"/><button class="nav" :data-page="id" :class="{on:page===id}" :title="pages[id]" :aria-current="page===id?'page':undefined" @click="go(id)"><i v-html="ic(id)"/><label>{{ pages[id] }}</label><span class="count" v-if="id==='news'&&unread">{{ unread }}</span></button></template></nav>
  <div class="bottom"><button class="nav" title="设置" @click="pop('settings')"><i v-html="ic('setup')"/><label>设置</label></button><div class="profile row"><button class="spaceuser row" @click="pop('settings')"><span class="avatar">S</span><div><b>Sword</b><small>个人空间</small></div></button><button class="icon" title="切换外观" @click="toggleTheme" v-html="ic(dark?'sun':'moon')"/></div></div>
 </aside>
 <main><div id="mobilebar" class="mobile between"><button title="菜单" class="icon" @click="collapse" v-html="ic('menu')"/><button class="word" @click="go('home')"><i v-html="bird(32)"/>Tern</button><button title="切换外观" class="icon" @click="toggleTheme" v-html="ic(dark?'sun':'moon')"/></div>
  <div id="page" :key="page" class="appear">
   <header v-if="page==='home'" class="hero"><div class="land"><img :src="day" class="day" alt=""><img :src="night" class="night" alt=""></div><div class="wrap"><h1>{{greeting}}，Sword</h1><p>{{date.toLocaleDateString('zh-CN',{month:'long',day:'numeric',weekday:'long'})}}<span class="sep">·</span><span class="newinfo">{{unread?`有 ${unread} 条未读`:'精选已读完'}}</span></p></div></header>
   <div class="wrap">
    <div v-if="page!=='home'" class="title"><h1>{{pages[page]}}</h1><p>{{sub}}</p></div>
    <div v-if="statusError" class="info space">{{statusError}}</div>
    <template v-if="page==='home'||page==='quota'">
     <div class="section between"><h2>{{page==='home'?'订阅额度':'我的订阅'}}</h2><div class="row small">{{msg}}<button class="icon" :disabled="busy" :class="{spin:busy}" :title="connected?'刷新额度':'连接订阅'" @click="refresh" v-html="ic(connected?'refresh':'setup',16)"/></div></div>
     <div class="quotas"><button v-for="(s,i) in slots" :key="i" class="quota" @click="pop('detail',i)">
      <div class="between qhead"><div class="brand row"><i v-html="logo(providers[i].id,27)"/>{{providers[i].name}}<span class="badge">{{providers[i].plan}}</span></div><i v-html="ic('right',17)"/></div>
      <template v-if="s.snapshot?.groups[0]"><Meters :group="s.snapshot.groups[0]" :old="stale(s,now)" :now="now"/><div class="sync"><span>{{s.snapshot.groups[0].name}}</span><span>{{s.busy||stale(s,now)?label(s,now):''}} {{stamp(s.checked)}}</span></div></template>
      <div v-else class="connectline"><div class="between"><span>{{s.snapshot?'未返回窗口':label(s,now)}}</span><span class="action">{{s.enabled?'查看详情':s.candidate?'确认连接':'连接指南'}} <i v-html="ic('arrow',15)"/></span></div><small>{{s.error|| (s.enabled?'仅使用官方返回的额度':s.candidate?`已找到 ${providers[i].cli}，等待确认`:`使用 ${providers[i].cli} 读取剩余量与重置时间`)}}</small></div>
     </button></div>
     <div v-if="page==='quota'" class="brief"><h2>最近记录 · 周额度已用</h2><div class="grid space"><div class="tile" v-for="(s,i) in slots" :key="i"><h3>{{providers[i].name}}</h3><div v-if="s.history.length" class="chart"><div class="bar" v-for="[d,name,v] in s.history.slice().reverse()" :key="d" :title="`${d} · ${name}`"><b>{{Math.round(v)}}%</b><i :style="{height:Math.max(1,v*.78)+'%'}"/><span>{{d.slice(5)}}</span></div></div><p v-else>暂无记录。首次成功获取周额度后会在这里显示。</p></div></div><div class="note">每个来源只记录首页展示组的每日最后一次周用量，最多保留 7 天。切换账号前请先断开连接，以免混合记录。</div></div>
    </template>
     <div v-if="page==='news'" class="between section"><small>{{unread}} 条未读</small><div class="row"><button class="plain small" :disabled="newsBusy" @click="updateNews">{{newsBusy?'更新中…':'更新情报'}}</button><button :disabled="unread===0" class="plain small" @click="read=stories.map((_,i)=>i)">全部已读</button></div></div>
     <div v-if="page==='news'&&liveNews.length" class="live-news"><div class="section"><h2>刚刚更新</h2></div><button v-for="item in liveNews" :key="item.url+item.title" class="live-item" @click="link(item.url)"><div class="between"><h3>{{item.title}} <span v-if="item.kind==='community'" class="badge community-badge">社区线索 · 待确认</span></h3><i v-html="ic('ext',15)"/></div><div class="meta">{{item.source}} · {{item.category}}{{item.date?` · ${item.date}`:''}}</div><p class="plain-line"><b>人话</b>{{item.plain}}</p><p class="impact-line"><b>对你</b>{{item.impact}}</p><details><summary>查看原文摘要</summary><p>{{item.summary||'打开来源查看完整内容。'}}</p></details></button></div>
    <div v-if="page==='news'&&newsError" class="info news-error">{{newsError}} 内置情报仍然可用。社区线索不会影响官方内容。</div>
    <div v-if="filters.length" class="filters"><button class="filter" v-for="v in filters" :key="v" :class="{on:v===filter}" @click="filter=v">{{v}}</button></div>
    <div v-if="page==='models'" class="grid"><template v-for="(m,i) in models" :key="i"><button class="tile" v-if="filter==='全部'||(filter==='ChatGPT'?'o':'g')===m[1]" @click="pop('model',i)"><div class="between"><div class="brand row"><i v-html="logo(m[1],23)"/>{{m[0]}}</div><i v-html="ic('right',17)"/></div><p>{{m[3]}}</p><div class="between"><span class="badge">{{m[2]}}</span><small>{{m[4]}} · 消耗{{m[5]}}</small></div></button></template></div>
    <div v-else-if="page!=='quota'" :class="{brief:page==='home'}"><div v-if="page==='home'" class="section between"><h2>情报精选</h2><button class="more" @click="go('news')">查看全部 <i v-html="ic('arrow',16)"/></button></div>
     <div v-for="k of list" :key="k" class="story"><button class="read" @click="pop(k[0]==='a'?'article':'resource',+k.slice(1))"><div v-if="k[0]==='a'" class="thumb" v-html="art(+k.slice(1))"/><div class="resource-icon" v-else v-html="ic(content(k)[1]==='提示词'?'copy':'tools',22)"/><div class="flex"><h3><span class="unread" v-if="k[0]==='a'&&!read.includes(+k.slice(1))"/>{{content(k)[0]}}</h3><div class="meta">{{k[0]==='a'?meta(content(k)):content(k)[2]}}</div></div><span v-if="k[0]==='r'" class="badge desktop">{{content(k)[1]}}</span></button><button class="icon" :title="saved.includes(k)?'取消收藏':'收藏'" @click="fav(k)" v-html="ic('save',18,saved.includes(k))"/></div>
     <div v-if="!list.length" class="empty"><i v-html="ic('book',31)"/><h3>{{page==='save'?'还没有收藏':'没有未读情报'}}</h3><button class="ctrl" @click="go('news')">浏览全部情报</button></div>
    </div>
   </div>
  </div>
 </main>
 <div id="dock"><form id="ask" @submit.prevent="mode='均衡';ask()"><button class="pick" type="button" @click="pop('choose')" aria-label="模型建议预览"><i v-html="ic('spark',21)"/><span>模型建议 · 预览</span></button><i class="vr"/><input v-model="task" placeholder="描述一下你想做的事…" maxlength="350" aria-label="描述任务"><button type="submit" class="solid" title="查看模型建议" v-html="ic('up')"/></form></div>
 <dialog ref="dlg" :aria-label="names[panel]" @click="outside" @close="note=''">
  <div class="between dtop"><b>{{names[panel]}}</b><button class="icon" title="关闭" @click="dlg?.close()" v-html="ic('close',20)"/></div>
  <div class="dmain" :key="panel">
   <template v-if="panel==='detail'||panel==='connect'||panel==='forget'">
    <div class="brand row"><i v-html="logo(p.id,28)"/>{{p.name}}<span class="badge">{{label(primary,now)}}</span></div>
    <template v-if="panel==='forget'"><p>将停止查询 {{p.name}} 并清除本机该来源的用量记录。官方客户端的登录和订阅不受影响。</p><div class="between"><button class="ctrl" @click="pop('detail',idx)">返回</button><button class="solid" :disabled="pending" @click="manage(false)">断开并清空</button></div></template>
     <template v-else-if="panel==='connect'"><p>请核对下面的程序确实来自官方。确认后，Tern 会运行它来查询当前登录账号的用量；不会发送模型任务，也不会兑换重置机会。</p><div class="info">{{primary.candidate}}</div><p>只在本地保存来源路径、日期、模型组和周已用百分比。连接后只在你点击「刷新额度」或从托盘选择刷新时查询。</p><div class="between"><button class="ctrl" @click="pop('detail',idx)">取消</button><button class="solid" :disabled="pending" @click="manage(true)">{{pending?'查询中…':'确认并查询'}}</button></div></template>
    <template v-else>
     <p v-if="!native">请在 Windows 应用中连接官方工具，浏览器预览不会访问账号。</p>
     <div v-if="primary.error" class="info space">{{primary.error}}</div>
     <template v-if="primary.snapshot"><p>最后确认于 {{stamp(primary.checked)}}{{stale(primary,now)?' · 记录已过期，不能确认当前余量。':''}}</p>
      <div v-for="g of primary.snapshot.groups" :key="g.name" class="detail"><h3>{{g.name}}</h3><Meters :group="g" :old="stale(primary,now)" :now="now"/><div v-for="(w,j) of [g.short,g.week]" :key="j"><small v-if="w?.reset">{{bucketNames[j]}}重置 · {{stamp(w.reset)}}</small></div></div>
      <div v-if="primary.snapshot.resets!=null" class="detail">可留存重置：{{primary.snapshot.resets}} 次<span v-if="primary.snapshot.expires"> · 已知最早到期 {{stamp(primary.snapshot.expires)}}</span></div>
     </template>
     <p>{{p.note}}</p><div v-if="native" class="info">{{primary.candidate||`暂未找到 ${p.cli}。安装桌面端不一定包含独立命令行。`}}</div>
     <div class="examples space"><button class="ctrl" @click="link(p.guide)">官方安装指南 <i v-html="ic('ext',15)"/></button><template v-if="native"><template v-if="!primary.enabled"><button class="ctrl" @click="exec(()=>selectExe(idx))">选择 {{p.cli}}</button><button class="solid" v-if="primary.candidate" @click="pop('connect',idx)">连接</button></template><template v-else><button class="ctrl" :disabled="primary.busy" @click="pop('forget',idx)">断开连接</button><button class="solid" :disabled="busy" @click="refresh">刷新额度</button></template></template></div>
    </template>
   </template>
   <template v-else-if="panel==='settings'"><h3>外观</h3><div class="filters"><button v-for="(n,i) in ['跟随系统','浅色','深色']" :key="n" class="filter" :class="{on:theme===['system','light','dark'][i]}" @click="theme=['system','light','dark'][i]">{{n}}</button></div>
    <div class="between detail">减少动效<button class="switch" role="switch" aria-label="减少动效" :aria-checked="reduced" @click="reduced=!reduced"><i/></button></div>
     <div v-if="native" class="between detail">关闭窗口时收到托盘<button class="switch" role="switch" aria-label="关闭窗口时收到托盘" :aria-checked="hide" @click="hide=!hide"><i/></button></div>
     <div v-if="native" class="between detail">额度刷新消息提醒<button class="switch" role="switch" aria-label="额度刷新消息提醒" :aria-checked="newsPush" @click="newsPush=!newsPush"><i/></button></div>
    <div class="between detail">启动画面<button class="ctrl" @click="dlg?.close();intro()">重新播放</button></div><div class="between detail">阅读记录与收藏<button class="ctrl" @click="pop('reset')">清空</button></div>
      <div class="info">Tern · {{appVersion}}<br>额度仍按需手动查询。提醒只检查公开情报，不读取账号、不执行模型任务。提醒默认每 15 分钟检查一次，关闭 Tern 后不会在后台运行。</div><button v-if="native" class="plain space" @click="quit">退出 Tern</button>
   </template>
   <template v-else-if="panel==='reset'"><p>清空本机所有收藏和已读记录？订阅连接与主题不变。</p><div class="between"><button class="ctrl" @click="pop('settings')">返回</button><button class="solid" @click="reset">确认清空</button></div></template>
   <template v-else-if="panel==='article'||panel==='resource'">
   <template v-if="panel==='article'"><div class="articleart" v-html="art(idx)"/><h2>{{story[0]}}</h2><small>{{meta(story)}}</small><div class="info"><h3>先说结论</h3>{{story[4]}}</div><p><b>具体变化</b><br>{{story[5]}}</p><div class="info"><h3>对你的影响</h3>{{story[6]}}</div></template>
    <template v-else><h2>{{resource[0]}}</h2><p>{{resource[2]}}</p><div class="info">{{resource[3]}}</div></template>
    <div class="between space"><button v-if="panel==='resource'&&!resource[4]" class="solid" @click="copy(resource[3])">复制提示词</button><button v-else class="ctrl" @click="link(panel==='article'?story[7]:resource[4])">阅读原文 <i v-html="ic('ext',16)"/></button><button class="icon" title="收藏或取消收藏" @click="fav(key)" v-html="ic('save',18,saved.includes(key))"/></div>
   </template>
   <template v-else-if="panel==='model'"><div class="brand row"><i v-html="logo(model[1],28)"/>{{model[0]}}</div><p>{{model[3]}}</p><div class="detail between" v-for="(t,i) in ['入口','速度','消耗','推理强度']" :key="t">{{t}}<b>{{i?model[i+3]:model[1]==='o'?'GPT 桌面端 / DSH':'Antigravity'}}</b></div><div class="info">{{model[7]}}</div><p>{{summary(slots[model[1]==='o'?0:1],now)}}</p><button class="ctrl" @click="link(model[1]==='o'?'https://learn.chatgpt.com/docs/models':'https://antigravity.google/docs/models/')">官方模型说明</button></template>
   <template v-else-if="panel==='search'"><input v-model="query" class="field" placeholder="搜索模型、情报、工具…" @keydown.enter.prevent="!$event.isComposing&&hits.length&&pop(hits[0].type,hits[0].i)"><div class="results"><button class="result" v-for="r in hits" :key="r.type+r.i" @click="pop(r.type,r.i)">{{r.title}}<small>{{r.tag}}</small></button><p v-if="!hits.length">没有匹配的内容。</p></div></template>
    <template v-else><div v-if="panel==='choose'" class="info preview-note">这是预览功能。它只按关键词、你的偏好和本机已知额度给建议，不会真正测试模型，也不会保证结果一定更好。</div><textarea v-if="panel==='choose'" v-model="task" class="field" rows="3" placeholder="你想完成什么任务？" maxlength="350"></textarea><div v-else class="info">{{task}}</div>
    <div class="filters"><button v-for="x in ['均衡','速度优先','质量优先','节省额度']" :key="x" class="filter" :class="{on:mode===x}" @click="mode=x">{{x}}</button></div>
     <template v-if="panel==='choose'"><small>试试这些任务</small><div class="examples"><button class="ctrl" v-for="t in demos" :key="t" @click="task=t;ask()">{{t}}</button></div><div class="between space"><small>本地规则 · 预览 · 不上传任务</small><button class="solid" :disabled="!task.trim()" @click="ask">查看建议</button></div></template>
     <template v-else><div class="info preview-note">这只是本地规则的初步建议。请先看模型选择器里是否真的有这个模型，再用一个小任务验证。</div><div v-if="choice.allBlocked" class="info">两个首页额度组都有限额耗尽，请先等待重置或核对其他可用组。</div><template v-else><div class="brand row"><i v-html="logo(first[1])"/>{{first[0]}}</div><p>{{choice.source?'Antigravity':'GPT 桌面端 / DSH'}} · {{first[6]}}{{first[6]==='自动分工'?'':'推理'}}</p><div class="info">{{first[7]}}<br>{{summary(slots[choice.source],now)}}</div><div class="detail space"><b>{{choice.blocked[1-choice.source]?'重置后备选':'备选'}} · {{second[0]}}</b><p>{{second[3]}}</p></div></template><div class="between"><button class="plain" @click="pop('choose')">修改任务</button><button v-if="!choice.allBlocked" class="solid" @click="copy(task.trim()+'\n'+first[7]+'\n列出验证结果和无法确认的部分。')">复制任务提示词</button></div></template>
   </template>
   <p v-if="error" class="accent" role="alert">{{error}}</p>
  </div>
  <div v-if="note" class="notice" role="status">{{note}}</div>
 </dialog>
 <div v-if="note" id="toast" class="show" role="status">{{note}}</div>
</template>

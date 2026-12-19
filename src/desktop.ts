import {isTauri,invoke} from '@tauri-apps/api/core'
import {getCurrentWindow} from '@tauri-apps/api/window'
import {listen} from '@tauri-apps/api/event'
import {reactive,ref} from 'vue'
import {blank, type Source,type Snapshot,stale} from './usage'

export const native=isTauri(),frame=native?getCurrentWindow():null
export const now=ref(Math.floor(Date.now()/1000)),slots=reactive([blank(),blank()]);
export const errorText=(e:unknown)=>typeof e==='string'?e:'暂时无法完成操作，请重试'
export const statusError=ref('')
export function closeMode(hide:boolean){if(native)invoke('close_behavior',{hide}).catch(e=>statusError.value=errorText(e))}
export function quit(){if(native)void invoke('quit')}
export function link(url:string){if(!native){window.open(url,'_blank','noopener,noreferrer');return}invoke('open_reference',{url}).catch(e=>statusError.value=errorText(e))}
async function load(){if(!native)return;const results=await invoke<Source[]>('sources');results.forEach((s,i)=>Object.assign(slots[i],s))}
export async function selectExe(i:number){let p=await invoke<string|null>('pick',{i});if(p)slots[i].candidate=p}
export async function consent(i:number){await invoke('connect',{i});await load();await update(i)}
export async function forget(i:number){await invoke('disconnect',{i});Object.assign(slots[i],blank());await load()}
export async function update(i:number){const s=slots[i];now.value=Math.floor(Date.now()/1000);if(!native||!s.enabled||s.busy)return;
 if(s.attempt&&now.value>=s.attempt&&now.value-s.attempt<31)return;
 s.busy=true;s.attempt=now.value;
 try{const data=await invoke<Snapshot>('refresh',{i});s.snapshot=data;s.checked=now.value=Math.floor(Date.now()/1000);s.error='';await load()}
 catch(e){s.error=errorText(e)}finally{s.busy=false}}
export function refreshAll(){return Promise.all(slots.map((_,i)=>update(i)))}
export async function start(auto:()=>boolean){
 const tick=()=>{now.value=Math.floor(Date.now()/1000);if(auto())slots.forEach((s,i)=>{const delta=now.value-s.attempt;
 // Failed/expired replies back off to normal cadence instead of polling endlessly.
 if(s.enabled&&(delta>=600||delta<0||(!s.error&&delta>=60&&stale(s,now.value)&&!stale(s,s.checked))))void update(i)})}
 setInterval(tick,15000);window.addEventListener('focus',tick);
 if(!native)return;
 try{await load();await listen('refresh-quota',()=>void refreshAll());await refreshAll()}catch(e){statusError.value=errorText(e)}
}

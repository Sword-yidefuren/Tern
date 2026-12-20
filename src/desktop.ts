import {isTauri,invoke} from '@tauri-apps/api/core'
import {getCurrentWindow} from '@tauri-apps/api/window'
import {ref} from 'vue'

export const native=isTauri(),frame=native?getCurrentWindow():null
export const now=ref(Math.floor(Date.now()/1000));
export const errorText=(e:unknown)=>typeof e==='string'?e:'暂时无法完成操作，请重试'
export const statusError=ref('')
export function closeMode(hide:boolean){if(native)invoke('close_behavior',{hide}).catch(e=>statusError.value=errorText(e))}
export function quit(){if(native)void invoke('quit')}
export function link(url:string){if(!native){window.open(url,'_blank','noopener,noreferrer');return}invoke('open_reference',{url}).catch(e=>statusError.value=errorText(e))}
export async function start(){
 const tick=()=>{now.value=Math.floor(Date.now()/1000)}
 setInterval(tick,15000);window.addEventListener('focus',tick);
}

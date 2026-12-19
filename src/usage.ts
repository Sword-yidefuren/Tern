export type Period={remaining:number;reset:number|null}
export type Group={name:string;short:Period|null;week:Period|null}
export type Snapshot={groups:Group[];resets:number|null;expires:number|null}
export type Source={candidate:string|null;enabled:boolean;history:[string,string,number][]}
export interface Slot extends Source{snapshot:Snapshot|null;busy:boolean;error:string;checked:number;attempt:number}
export const blank=():Slot=>({candidate:null,enabled:false,history:[],snapshot:null,busy:false,error:'',checked:0,attempt:0})
export const providers=[
 {name:'ChatGPT',plan:'Plus',id:'o',cli:'codex.exe',guide:'https://developers.openai.com/codex/cli/',note:'选择官方 Codex 命令行，使用与桌面端相同的 ChatGPT 账号登录。DSH 若共用这份额度，不再重复统计。'},
 {name:'Antigravity',plan:'AI Pro',id:'g',cli:'agy.exe',guide:'https://antigravity.google/docs/install?tab=cli',note:'需要独立的 Antigravity CLI 1.5.22 或以上。用同一 Google 账号登录，不能使用 API Key。首页优先展示 Gemini 组。'}]
export function stale(s:Slot,now:number){return Boolean(s.snapshot&&(s.error||now-s.checked>=900||now<s.checked||s.snapshot.groups.some(g=>[g.week,g.short].some(w=>w?.reset!=null&&w.reset<=now))||(s.snapshot.expires!=null&&s.snapshot.expires<=now)))}
export function label(s:Slot, now:number){if(!s.enabled)return '未连接';if(s.busy)return '查询中';if(stale(s,now))return '待更新';if(s.error)return '查询失败';return s.snapshot?'已连接':'等待查询'}
export function eta(end:number|null|undefined,now:number){if(!end)return '重置时间未知';const delta=Math.ceil((end-now)/60);if(delta<=0)return '等待重新确认';let d=Math.floor(delta/1440),h=Math.floor(delta%1440/60),m=delta%60;
return [d?`${d} 天`:'',h?`${h} 小时`:'',m&&!d?`${m} 分`:''].filter(Boolean).join(' ')+'后重置'}
export function pct(v:number){return v>0&&v<1?'<1':v>99&&v<100?'>99':String(Math.round(v))}
export function summary(s:Slot,now:number){const g=s.snapshot?.groups[0];if(!g||stale(s,now))return '没有已确认的实时余量，请在客户端确认。';return `5 小时 ${g.short?pct(g.short.remaining)+'%':'未知'} · 每周 ${g.week?pct(g.week.remaining)+'%':'未知'}。`}
export function pickModel(task:string,pref:string,slots:Slot[],now:number){
 const deep=/超时|竞态|排[障查]|并发|疑难|协议|调试|bug|故障|推理|研究|异常|崩溃|死锁/i.test(task),image=/界面|图片|截图|图表|原型|视觉|设计稿|照片/.test(task),quick=/测试|样式|批量|重命名|脚本|提取|摘要|分类/.test(task),multi=/重构|迁移|多文件|跨模块/.test(task),repo=/架构|仓库|源码|代码库/.test(task)
 let i=image?4:deep?2:multi?5:repo?3:quick?1:0
 if(pref==='速度优先')i=image?4:deep||multi||repo?0:1
 if(pref==='质量优先')i=image?4:deep||multi?2:quick?0:3
 if(pref==='节省额度')i=image?4:1
 let alt=[deep?3:1,0,3,2,1,0][i];let source=[0,1,0,1,0,1][i]
 const blocked=slots.map(s=>{const g=s.snapshot?.groups[0];return !!g&&!stale(s,now)&&(g.short?.remaining===0||g.week?.remaining===0)})
 if(blocked[source]&&!blocked[1-source]){[i,alt]=[alt,i];source=1-source}
 return {i,alt,source,blocked,allBlocked:blocked.every(Boolean)}
}

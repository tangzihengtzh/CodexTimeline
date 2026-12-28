"use strict";
const $ = s => document.querySelector(s);
const el = id => document.getElementById(id);
const esc = v => String(v??'').replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
const icons = {
 settings:'M10 2h4l.6 2.5 2 .9 2.2-1.2 2.8 3-1.3 2.2.8 2.1 1 .3v2.2l-2 .7-.9 1.9 1 2-2.5 2.4-2.2-.9-1.2.6-.6 1.3H10l-.6-2-1.9-.9-2.1 1.1-2.6-2.6 1-2-1-2L1 13v-3l2-.6.8-1.8-1-2L6 3l2 1.3 1.4-.6zM15.5 12a3.5 3.5 0 1 1-7 0 3.5 3.5 0 0 1 7 0',
 minus:'M5 12h14', monitor:'M3 4h18v13H3zM8 21h8m-4-4v4',
 power:'M12 2v10M6 5a9 9 0 1 0 12 0',tray:'M3 4h18v12H3zM3 20h12m4 0h2',
 log:'M5 3h10l4 4v14H5zM14 3v5h5M9 12h6m-6 4h5',
 trash:'M3 6h18M6 6l1 15h10l1-15M9 6V3h6v3m-5 5v6m4-6v6',
 download:'M12 3v12m-5-5 5 5 5-5M4 16v5h16v-5',
 map:'M2 12h20M7 12V8m10 4v4M3 3h8v5H3zM13 16h8v5h-8z',
 home:'M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z',
 line:'M3 3v18h18M7 6h7M10 11h9M6 16h5',
 wait:'M5 3h14M5 21h14M7 3v3q0 3 5 6-5 3-5 6v3M17 3v3q0 3-5 6 5 3 5 6v3M8.5 7h7',
 search:'M18 10.5a7.5 7.5 0 1 1-15 0 7.5 7.5 0 0 1 15 0M16 16l5 5',
 folder:'M3 6a2 2 0 0 1 2-2h5l2 3h7a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2zM3 10h18',
 add:'M12 5v14M5 12h14',
 back:'M15 6l-6 6 6 6',right:'M9 6l6 6-6 6',down:'M6 9l6 6 6-6',
 close:'M6 6l12 12M6 18L18 6',
 refresh:'M20 10a8 8 0 0 0-14-3L4 9M4 4v5h5M4 14a8 8 0 0 0 14 3l2-2M20 20v-5h-5',
 moon:'M20.6 14a9 9 0 0 1-10.7-11A9.1 9.1 0 1 0 20.6 14z',
 sun:'M17 12a5 5 0 1 1-10 0 5 5 0 1 1 10 0M12 2v2M12 20v2M2 12h2M20 12h2M5 5l1 1M19 19l-1-1M19 5l-1 1M6 18l-1 1',
 database:'M20 6c0 4-16 4-16 0s16-4 16 0v12c0 4-16 4-16 0V6M4 12c0 4 16 4 16 0',
 jump:'M6 18 18 6M6.5 6H18v11.5',
 edit:'M5 15 16 4a2.8 2.8 0 0 1 4 4L9 19l-6 2zM14 6l4 4',
 copy:'M9 8h11v13H9zM15 5V3H4v12h2',
 check:'m4 12 5 5L20 6',
 date:'M4 5h16v16H4zM8 3v4M16 3v4M4 10h16M8 14h2M14 14h2M8 17h2',
 flag:'M5 21V4q4-3 8 0t7 0v10q-3 3-7 0t-8 0',
 talk:'M4 4h16v13H9l-5 4zM8 9h8m-8 4h5',
 book:'M5 3h14v18H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2M3 19a2 2 0 0 1 2-2h14M8 7h7M8 11h4',
 clock:'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 7v5l3 2',
 target:'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M16 12a4 4 0 1 1-8 0 4 4 0 1 1 8 0',
};
const ico=(n,size=17)=>`<svg width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${icons[n]}"/></svg>`;
const button=(act,icon,label='',cls='',title=label,more='')=>`<button data-a="${act}" class="${cls}" title="${esc(title)}" aria-label="${esc(title)}" ${more}>${icon?ico(icon):''}${esc(label)}</button>`;
const badge=status=>`<span class="badge ${status}"><i></i>${statuses[status]}</span>`;
const statuses={active:'进行中',waiting:'等待反馈',blocked:'受阻',paused:'已暂停',ready:'可继续',done:'已完成'};
const kinds={join:'登记',leave:'停用',progress:'进展',decision:'决策',note:'备注',status:'状态',commit:'提交',history:'补录'};
const eventLabel=e=>e.detail?.milestone||kinds[e.kind];
const projectHistory=e=>e?.kind==='history'&&!e.thread&&e.detail?.scope==='project';
const pages={home:'项目总览',line:'时间线',wait:'等待与跟进',folder:'项目库',settings:'设置',manage:'数据管理'};
const dateKey=d=>`${d.getFullYear()}-${String(d.getMonth()+1).padStart(2,0)}-${String(d.getDate()).padStart(2,0)}`;
const today=()=>dateKey(new Date());
const day=(key,n=0)=>{let d=new Date(key+'T12:00:00');d.setDate(d.getDate()+n);return dateKey(d)};
const age=at=>at?Math.round((Date.parse(today())-Date.parse(at.slice(0,10)))/86400000):null;
const short=at=>at?at.slice(0,10).replaceAll('-','.'):'—';
const stamp=at=>at?short(at)+' '+at.slice(11,16):'—';
const recent=at=>!at?'暂无推进':age(at)===0?'今天':age(at)===1?'昨天':age(at)+' 天前';
const isProgress=e=>['progress','decision','commit','history'].includes(e.kind);
const due=t=>t.state.status!=='done'&&t.state.follow_up&&t.state.follow_up<=today();
const follow=t=>['waiting','ready','blocked'].includes(t.state.status)||!!t.state.follow_up;
const select=(id,opts,val)=>`<select id="${id}">${Object.entries(opts).map(([v,n])=>`<option value="${esc(v)}" ${String(v)===String(val)?'selected':''}>${esc(n)}</option>`).join('')}</select>`;
const unique=arr=>[...new Set(arr)];
const empty=(text,icon='folder')=>`<div class="empty">${ico(icon,28)}<span>${esc(text)}</span></div>`;
const lastThread=t=>t.events.find(e=>e.thread&&t.links.some(l=>l.thread===e.thread&&!l.revoked))?.thread||t.links.find(l=>!l.revoked)?.thread||t.links[0]?.thread;
const jump=(t,th,label='继续对话',cls='primary')=>button(`open:${t.id}:${th||lastThread(t)}`,'jump',label,cls,'在 Codex 中打开原对话');
let page='home',q='',category='',filter='',selected=0,focusEvent=0,period=14,end=today(),picked='',collapsed=new Set();
let db={tasks:[],events:[],bindings:[]},info={},pending=new Map(),seq=0,loaded=false;
const task=id=>db.tasks.find(t=>t.id===+id);
const main=el('main'),side=el('side'),detail=el('detail'),modal=el('modal');
const notify=(message,error=false)=>{
    const t=el("toast"); (modal.open?modal:detail.open?detail:document.body).append(t);t.textContent=message;t.className=error?'show error':'show';
    clearTimeout(t.timer); t.timer=setTimeout(()=>t.className='',error?6500:3400);
};
const fail=e=>notify(e.message||String(e),true);
function rpc(action,args={}){
    return new Promise((resolve,reject)=>{
        const ticket=++seq;
        pending.set(ticket,{resolve,reject});
        window.ipc.postMessage(JSON.stringify({seq:ticket,action,...args}));
    });
}
window.reply=(i,msg)=>{
    const p=pending.get(i); if(!p)return;
    pending.delete(i);
    if(msg.warning)notify(msg.warning,true);
    if(msg.error)p.reject(new Error(msg.error));else p.resolve(msg.data);
};
async function refresh(force=false){
    const data=await rpc('load',force?{}:{known:db.generation});
    if(!data)return;
    db=data; loaded=true;
    // Consent changes stay in the audit trail. The bindings describe them in the UI.
    db.events=db.events.filter(e=>e.kind!=='join'&&e.kind!=='leave');
    for(const t of db.tasks){
        t.links=db.bindings.filter(b=>b.task===t.id);
        t.events=db.events.filter(e=>e.task===t.id);
        t.last=t.events[0];
        t.activity=t.links.map(b=>b.activity).filter(Boolean).sort().pop();
        t.search=JSON.stringify(t).toLowerCase();
    }
    render();
    if(detail.open)showTask(selected,focusEvent,true);
}
function shell(){
    const waiting=db.tasks.filter(follow).length;
    const config=page==='settings'||page==='manage';
    const types=unique(db.tasks.map(t=>t.category||'未分类'));
    const nav=(key,n)=>`<button class="nav ${!q&&(key===page||key==='settings'&&config)?'chosen':''}" data-a="page:${key}" title="${pages[key]}" aria-label="${pages[key]}">${ico(key,18)}<span>${pages[key]}</span>${n?`<small>${n}</small>`:''}</button>`;
    side.innerHTML=`
    <div class="brand"><svg width="34" height="34" viewBox="0 0 64 64"><rect width="64" height="64" rx="14" fill="#17393b"/><path d="M24 18h26M25 46h21" stroke="#5ae0ba" stroke-width="8" stroke-linecap="round"/><path d="M14 32h26" stroke="#e6fff8" stroke-width="8" stroke-linecap="round"/></svg><b>Codex Timeline</b></div>
    ${nav('home')}${nav('line')}${nav('wait',waiting)}${nav('folder')}
    <div class="categories">${types.length?['',...types].map((c,i)=>`<button class="nav type ${c===category&&!config&&!q?'selected':''}" data-a="cat" data-value="${esc(c)}" title="${esc(c||'全部分类')}"><i style="--dot:${['#99acbf','#61ceb1','#bcabeb','#ffb684','#77a8ed'][i%5]}"></i><em class="clip">${esc(c||'全部分类')}</em><small>${unique(db.tasks.filter(t=>!c||(t.category||'未分类')===c).map(t=>t.project_id)).length}</small></button>`).join(''):''}</div>
    <div class="bottom">${nav('settings')}</div>`;
    el('compactCategory').innerHTML=!config&&!q&&types.length?select('smallFilter',Object.fromEntries(['',...types].map(t=>[t,t||'全部分类'])),category):'';
    if(el('smallFilter'))el('smallFilter').onchange=e=>{reset();mapView.reset();category=e.target.value;render()};
    el('tools').innerHTML=button('refresh','refresh','','icon','刷新数据')+(page==='settings'&&!q?'':button('theme',document.body.classList.contains('dark')?'sun':'moon','','icon','切换明暗主题'));
}
const visible=()=>db.tasks.filter(t=>{
    if(q)return t.search.includes(q.toLowerCase());
    if(category&&(t.category||'未分类')!==category)return false;
    return (page==='line'&&mapView.isDiagram())||!filter||t.state.status===filter;
});
function filters(){
    return select('filter',{'':'全部状态',...statuses},filter);
}
const title=(name,tools='',sub='')=>`<div class="spread heading"><div><h1>${esc(name)}</h1>${sub?`<p>${esc(sub)}</p>`:''}</div>${tools}</div>`;
const heading=(name,tools='')=>`<div class="spread section"><h2>${esc(name)}</h2>${tools}</div>`;
function overview(ts){
    const events=db.events.filter(e=>isProgress(e)&&ts.some(t=>t.id===e.task));
    const count=unique(ts.map(t=>t.project_id)).length;
    const cells={};
    for(let e of events){let k=e.at.slice(0,10);cells[k]=(cells[k]||0)+1}
    const base=day(today(),-7*22-((new Date().getDay()+6)%7));
    let grid='',lastMonth='';
    for(let w=0;w<23;w++){
        const key=day(base,w*7);const month=+key.slice(5,7);
        grid+=`<div class="week"><small>${month!==lastMonth?month+'月':''}</small>`;
        lastMonth=month;
        for(let i=0;i<7;i++){
            const d=day(key,i),v=cells[d]||0;
            grid+=`<button class="heat lv${Math.min(v,4)} ${d===today()?'current':''}" ${d>today()?'disabled':''} data-a="day:${d}" title="${d} · ${v} 次推进" aria-label="${d} ${v} 次推进"></button>`;
        }
        grid+='</div>';
    }
    return `<section class="panel stats">
    <div class="numbers"><div class="big">${count}<span>个项目 · ${ts.length} 个任务</span></div>
    <div class="statrow">${[['active','进行中'],['waiting','等待反馈'],['done','已完成']].map(([s,n])=>`<button class="${s}" data-a="filter:${s}"><b>${ts.filter(t=>t.state.status===s).length}</b><span><i></i>${n}</span></button>`).join('')}</div></div>
    <div class="activity"><div class="spread"><b>推进记录 <span class="quiet">近 23 周 · ${events.filter(e=>e.at.slice(0,10)>=base).length} 次</span></b><div class="legend">少 ${[0,1,2,3,4].map(i=>`<i class="lv${i}"></i>`).join('')} 多</div></div>
    <div class="plot"><div class="week labels"><small></small><span>一</span><span></span><span>三</span><span></span><span>五</span><span></span><span>日</span></div>${grid}</div></div>
    </section>`;
}
function taskRow(t){
    return `<div class="taskrow" data-a="detail:${t.id}" tabindex="0">
    <div><b class="clip">${esc(t.project)}</b><span class="clip">${esc(t.title)}</span></div>
    <div>${badge(t.state.status)}</div>
    <div title="${esc(t.last?.summary)}"><div class="clip">${esc(t.last?.summary||'已登记，尚无进展')}</div><span class="clip">${esc(t.state.reason||t.state.next||t.category||'未分类')}</span></div>
    <div><b>${recent(t.progress)}</b><span>${short(t.progress)}</span></div>
    <div><b>${short(t.file)}</b><span>${t.file?t.file.slice(11,16):'未关联文件'}</span></div>
    ${button(`open:${t.id}:${lastThread(t)}`,'jump','','icon soft','继续原对话')}</div>`;
}
function table(ts){
    return !ts.length?empty('没有符合条件的任务'):`<section class="panel table">
    <div class="taskrow th"><span>项目 / 任务</span><span>状态</span><span>当前进度 / 下一步</span><span>最近推进</span><span>文件改动</span><span></span></div>
    ${ts.map(taskRow).join('')}</section>`;
}
function feed(events,showProject=true){
    return events.length?`<section class="panel feed">${events.map(e=>{
        const t=task(e.task);
        return `<div tabindex="0" class="feedrow" data-a="detail:${t.id}:${e.id}"><time>${stamp(e.at)}</time><i class="node ${e.kind}"></i><small>${esc(eventLabel(e))}</small>${showProject?`<b class="clip">${esc(t.project)}</b>`:''}<span class="clip">${esc(e.summary)}</span>${e.signature?`<code>${esc(e.signature)}</code>`:''}${ico('right',14)}</div>`;
    }).join('')}</section>`:empty('暂无记录','clock');
}
function home(ts){
    const all=db.tasks.filter(t=>!category||(t.category||'未分类')===category);
    const needs=all.filter(t=>due(t)||t.state.status==='ready');
    const date=new Intl.DateTimeFormat('zh-CN',{month:'long',day:'numeric',weekday:'long',year:'numeric'}).format(new Date());
    if(!all.length)return title(category||'项目总览',button('register','add','登记任务','primary'))+empty('暂无项目');
    return title(category||'项目总览',button('register','add','登记任务','primary'),date)+overview(all)+
    (needs.length?`<button class="banner" data-a="page:wait">${ico('flag')} ${needs.length} 项待跟进或已具备恢复条件 ${ico('right')}</button>`:'')+
    heading('最近推进',filters())+table(ts.slice(0,6))+
    (ts.length>6?`<button class="more" data-a="page:folder">查看全部 ${ts.length} 个任务 ${ico('right')}</button>`:'')+
    heading('最近动态',button('page:line','line','查看时间线','plain'))+
    feed(db.events.filter(e=>ts.some(t=>t.id===e.task)).slice(0,10));
}
function timelineGrid(ts){
    const unit=period<=30?1:period===90?7:30,cols=Math.ceil(period/unit);
    const start=day(end,1-period);
    const keys=Array.from({length:cols},(_,i)=>day(start,i*unit));
    const label=k=>period>30?`${+k.slice(5,7)}/${+k.slice(8)}`:`${+k.slice(8)}<small>${'日一二三四五六'[new Date(k+'T12:00:00').getDay()]}</small>`;
    const header=`<div class="tlrow dates"><b>项目 / 子任务</b>${keys.map(k=>`<button data-a="pick:${k}" class="${picked===k?'focus':''}">${label(k)}</button>`).join('')}<b>最近推进</b></div>`;
    const groupRow=(name,tasks,project=false)=>{
        const id=tasks[0].project_id,fold=collapsed.has(id);
        const all=tasks.flatMap(t=>t.events).sort((a,b)=>b.at.localeCompare(a.at));
        const cells=keys.map((k,i)=>{
            const evs=all.filter(e=>e.at.slice(0,10)>=k&&e.at.slice(0,10)<(keys[i+1]||day(end,1)));
            const event=evs[0];
            const status=event?.detail?.state?.status;
            const color=event?(['waiting','done','blocked','ready','paused'].includes(status)?status:isProgress(event)?'active':'meta'):'';
            return `<button class="cell ${picked===k?'focus':''}" data-a="${event&&evs.length===1?'detail:'+event.task+':'+event.id:'pick:'+k}" title="${esc(evs.map(e=>e.at.slice(0,10)+' '+e.summary).join('\n')||k)}">${event?`<span class="${color}">${evs.length>1?evs.length:''}</span>`:''}</button>`;
        }).join('');
        return `<div class="tlrow ${project?'parent':'child'}"><button data-a="${project?'fold:'+id:'detail:'+tasks[0].id}" title="${esc(name)}">${ico(project?(fold?'right':'down'):'target',14)}<span class="clip">${esc(name)}</span></button>${cells}<span>${short(tasks.map(t=>t.progress).filter(Boolean).sort().pop())}</span></div>`;
    };
    const rows=unique(ts.map(t=>t.project_id)).map(id=>{
        const group=ts.filter(t=>t.project_id===id);
        return groupRow(group[0].project,group,true)+(collapsed.has(id)?'':group.map(t=>groupRow(t.title,[t])).join(''));
    }).join('');
    const from=picked||start,to=picked?day(picked,unit-1):end;
    const evs=db.events.filter(e=>ts.some(t=>t.id===e.task)&&e.at.slice(0,10)>=from&&e.at.slice(0,10)<=to);
    return `
    <div class="spread timelineTools"><div class="row">${button('prev','back','','border','上一段')}<b>${short(start)} — ${short(end)}</b>${button('next','right','','border','下一段')}${button('today','','今天','border')}</div>
    ${select('period',{7:'7 天',14:'14 天',30:'30 天',90:'季度 · 按周',365:'年度 · 每 30 天'},period)}</div>
    <section class="panel"><div class="timewrap" id="grid"><div style="--cols:${cols};min-width:${290+cols*34}px">${header+rows}</div></div>
    <div class="key">${[['active','进展'],['waiting','等待'],['blocked','受阻'],['ready','可继续'],['done','完成'],['meta','其他']].map(([c,n])=>`<span class="${c}"><i></i>${n}</span>`).join('')}</div></section>
    ${heading((picked?short(from)+(unit>1?' 至 '+short(to):''):'区间记录')+' · '+evs.length,picked?button('unpick','close','清除日期','plain'):'')}${feed(evs)}`;
}
function waiting(ts){
    const items=ts.filter(follow).sort((a,b)=>Number(!!due(b))-Number(!!due(a))||(a.state.follow_up||'9999').localeCompare(b.state.follow_up||'9999'));
    return title('等待与跟进',filters())+
        (items.length?`<div class="cardgrid">${items.map(t=>{
            const s=t.state;
            return `<article class="panel work"><div class="spread">${badge(s.status)}<span class="${due(t)?'due':'quiet'}">${s.follow_up?short(s.follow_up)+' 跟进':''}</span></div><h2>${esc(t.project)}</h2><b>${esc(t.title)}</b>
            <p>${esc(s.reason||s.unresolved||t.last?.summary)}</p>${s.resume||s.next?`<div class="hint">${s.resume?'恢复条件':'下一步'}　${esc(s.resume||s.next)}</div>`:''}
            <div class="spread"><span class="quiet">已持续 ${age(t.changed)} 天</span>${button('detail:'+t.id,'right','查看任务','plain')}</div></article>`;
        }).join('')}</div>`:empty('没有等待反馈、受阻或需要跟进的任务','check'));
}
function library(ts){
    return title(category||'项目库',button('register','add','登记任务','primary'))+heading(`共 ${unique(ts.map(t=>t.project_id)).length} 个项目 · ${ts.length} 个任务`,filters())+
        (ts.length?unique(ts.map(t=>t.project_id)).map(id=>{
            const tasks=ts.filter(t=>t.project_id===id),t=tasks[0];
            const file=tasks.map(s=>s.file).filter(Boolean).sort().pop();
            return `<div class="spread project"><b>${ico('folder')} ${esc(t.project)}</b>${projectColors.control(t)}<span class="clip" title="${esc(t.root)}">${esc(t.root)}</span><small class="quiet">最后改动 ${short(file)}</small>${button('dir:'+t.id,'jump','目录','plain')}</div>`+table(tasks);
        }).join(''):empty('暂无匹配项目'));
}
function render(){
    mapView.remember();
    shell();const ts=visible();
    if(q){
        const es=db.events.filter(e=>JSON.stringify([e.summary,e.signature,e.commit,e.detail]).toLowerCase().includes(q.toLowerCase()));
        main.innerHTML=title('搜索结果',button('clear','close','清除搜索','border'),`“${q}” · ${ts.length} 个任务`)+table(ts)+heading(`匹配记录 · ${es.length}`)+feed(es);
    }else main.innerHTML=({home,line:mapView.view,wait:waiting,folder:library,settings:preferences.view,manage:preferences.manage})[page](ts);
    mapView.restore();
}
function showTask(id,event=0,preserve=false){
    document.body.append(el("toast"));
    const t=task(id); if(!t)return;
    selected=t.id;focusEvent=+event;
    const s=t.state,scroll=detail.querySelector('.body')?.scrollTop||0;
    const text=(k,v)=>v?`<div class="pair"><b>${k}</b><div>${esc(v)}</div></div>`:'';
    const focused=t.events.find(e=>e.id===focusEvent);
    const latestSig=t.events.find(e=>e.signature);
    const sig=e=>`<button class="signature" title="复制提交署名，在 Codex 中搜索聊天" data-a="signature:${e.id}">${esc(e.signature)}${ico('copy',14)}</button>`;
    detail.innerHTML=`
    <div class="dialoghead"><b>${esc(t.project)}　<span class="quiet">#${id}</span></b>${button('dismiss','close','','icon','关闭')}</div>
    <div class="body">
    <div class="spread">${badge(s.status)}<span class="quiet">${t.links.filter(l=>!l.revoked).length} 个监测对话</span></div>
    <h1>${esc(t.title)}</h1>
    <div class="path">${esc(t.root)}</div>
    <div class="row actions">${button('dir:'+id,'folder','项目目录','border')}${button('changelog:'+id,'book','变更记录','border')}${button('new:'+id,'add','新对话接手','border')}</div>
    <section class="summary">${text('当前进展',t.events.find(isProgress)?.summary||'暂无进展')}${text('下一步',s.next)}${text('遗留问题',s.unresolved)}${text('当前原因',s.reason)}${text('恢复条件',s.resume)}${text('计划跟进',s.follow_up)}</section>
    <div class="times">${[['实际推进',t.progress],['文件改动',t.file],['对话活动',t.activity],['Git 提交',t.commit],['状态变化',t.changed],['首次登记',t.created]].map(([k,v])=>`<div>${k}<b>${stamp(v)}</b></div>`).join('')}</div>
    ${heading('关联对话',button('link:'+id,'add','关联对话','plain'))}
    ${t.links.map(l=>`<div class="binding"><div><b class="clip" title="${esc(l.thread_title||l.thread)}">${esc(l.thread_title||l.thread.slice(0,8)+'…'+l.thread.slice(-6))}</b><span>${l.revoked?'已停止监测':l.activity?stamp(l.activity)+(l.activity_kind==='Interrupt'?' 已中断':' 活动'):short(l.granted)+' 登记'}</span></div>${button('url:'+l.thread,'copy','','icon','复制对话链接')}${!l.revoked?button(`stop:${id}:${l.thread}`,'','停止监测','quietbtn'):''}${jump(t,l.thread,'打开','plain')}</div>`).join('')}
    ${latestSig?`<div class="fallback">${sig(latestSig)}</div>`:''}
    ${heading(`进度记录 · ${t.events.length}`)}
    <div class="events">${t.events.map(e=>{
        const st=e.detail?.state||{};
        return `<article id="evt${e.id}" class="${e.id===focusEvent?'highlight':''}">
        <div class="row"><i class="node ${e.kind}"></i><small>${esc(eventLabel(e))}</small><time>${stamp(e.at)}</time>
        ${e.thread?button(`open:${id}:${e.thread}`,'jump','','icon','打开此记录的原对话'):projectHistory(e)?'<small>项目</small>':'<small>手动</small>'}</div>
        <p>${esc(e.summary)}</p>${e.signature?sig(e)+` <code>${esc(e.commit.slice(0,9))}</code>`:''}
        ${projectHistory(e)?text('Git 提交',e.detail.commit)+text('提交署名',e.detail.signature):''}
        ${text('技术决策',e.detail.decision)}
        ${st.status?`<details ${e.id===focusEvent?'open':''}><summary>当时的现场 · ${statuses[st.status]}</summary>${text('下一步',st.next)}${text('遗留问题',st.unresolved)}${text('原因',st.reason)}${text('恢复条件',st.resume)}${text('计划跟进',st.follow_up)}${text('相关文件',e.detail.files?.join('\n'))}</details>`:''}</article>`;
    }).join('')}</div></div>
    <footer>${button('edit:'+id,'edit','记录进度','border')}${projectHistory(focused)?'':jump(t,focused?.thread)}</footer>`;
    if(!detail.open)detail.showModal();
    if(preserve)detail.querySelector('.body').scrollTop=scroll;
    else if(focusEvent)el('evt'+focusEvent)?.scrollIntoView({block:'center'});
    else detail.querySelector('.body').scrollTop=0;
}
function popup(name,body,submit,label='保存'){
    document.body.append(el("toast"));
    modal.oncancel=null;
    modal.innerHTML=`<div class="dialoghead"><b>${esc(name)}</b>${button('cancel','close','','icon','关闭')}</div><form id="form"><div class="body">${body}<div id="validation" role="alert"></div></div>
    <footer><button type="button" class="border" data-a="cancel">${submit?'取消':'关闭'}</button>${submit?`<button type="submit" class="primary">${esc(label)}</button>`:''}</footer></form>`;
    modal.showModal();modal.querySelector('.body').scrollTop=0;
    el('form').onsubmit=async e=>{
        e.preventDefault(); if(!submit)return;
        const save=modal.querySelector('[type=submit]'); if(save.disabled)return;
        save.disabled=true;
        try{
            const next=await submit(Object.fromEntries(new FormData(e.target)));
            modal.close();await refresh(true); if(next)showTask(next);
            notify(label==='打开新对话'?'已请求打开新对话':'已保存');
        }catch(err){el('validation').textContent=err.message;el('validation').scrollIntoView({block:'center'});save.disabled=false;}
    };
}
function register(id=0){
    const t=task(id);
    popup(t?'关联已有对话':'登记项目任务',`
    ${t?`<p>${esc(t.project)} · ${esc(t.title)}</p>`:`
    <label>项目根目录<div class="row"><input name="root" required>${button('browseProject','folder','','border','选择项目目录','type="button"')}</div></label>
    <div class="cols"><label>项目名称<input name="project" required maxlength="100"></label>
    <label>分类<input name="category" maxlength="50"></label></div>
    ${projectColors.field()}
    <label>任务名称<input name="title" required maxlength="140"></label>`}
    <label>Codex 本地对话链接<input name="thread" required placeholder="codex://threads/…"></label>
    <label>对话简称（可选）<input name="thread_title" maxlength="100"></label>
    <label class="consent"><input name="consent" type="checkbox" required>同意在本机监测这项任务与指定对话</label>`,
    data=>rpc('register',{...data,id,...(t?{}:{color:projectColors.normalize(data.color)}),consent:data.consent==='on'}),'确认登记');
    if(!t)projectColors.registration();
}
function edit(id){
    const t=task(id),s=t.state;
    popup('记录进度 · #'+id,`
    <div class="cols"><label>记录类型${select('kind',{progress:'实质推进',decision:'技术决策',status:'仅更新状态',note:'备注'},'progress')}</label>
    <label>当前状态${select('status',statuses,s.status)}</label></div>
    <label>本次摘要<textarea name="summary" maxlength="4000" required></textarea></label>
    <label>下一步<textarea name="next">${esc(s.next)}</textarea></label>
    <label>遗留问题<input name="unresolved" value="${esc(s.unresolved)}"></label>
    <div class="cols"><label>原因<input name="reason" value="${esc(s.reason)}"></label><label>恢复条件<input name="resume" value="${esc(s.resume)}"></label></div>
    <label>计划跟进日期<input type="date" name="follow_up" value="${esc(s.follow_up)}"></label>
    <label>本次技术决策<textarea name="decision"></textarea></label>`,
    data=>rpc('update',{id,event:{...data,kind:el('kind').value,status:el('status').value,rev:t.rev}}));
    el('status').onchange=()=>{
        for(const k of ['reason','resume','follow_up'])el('form').elements[k].value=el('status').value===s.status?s[k]:'';
        if(el('kind').value==='progress')el('kind').value='status';
    };
}
async function copy(value){
    try{await navigator.clipboard.writeText(value)}
    catch{
        const area=document.createElement('textarea');
        (modal.open?modal:detail.open?detail:document.body).append(area);
        area.value=value;area.select();
        const ok=document.execCommand('copy');area.remove();
        if(!ok)throw Error('复制失败，请手动复制');
    }
    notify('已复制 · '+value);
}
function reset(){q='';el('query').value='';filter='';picked='';main.scrollTop=0}
async function act(node){
    let [a,v,extra]=node.dataset.a.split(':'),id=+v;
    switch(a){
        case 'map':mapView.action(v,extra);return;
        case 'prefs':return preferences.action(v,extra,node);
        case 'browseProject':{
            const path=await rpc('pick',{kind:'project'});
            if(path){
                const input=el('form').elements.root;
                input.value=path;input.dispatchEvent(new Event('input'));
            }
            return;
        }
        case 'page':reset();mapView.reset();page=v;break;
        case 'cat':reset();mapView.reset();category=node.dataset.value;if(page==='settings'||page==='manage')page='home';break;
        case 'clear':reset();break;
        case 'theme':document.body.classList.toggle('dark');localStorage.setItem('theme',document.body.className);if(page==='settings'&&!q)render();else shell();return;
        case 'refresh':info=await rpc('info');await refresh(true);notify("已刷新");return;
        case 'filter':filter=filter===v?'':v;break;
        case 'detail':showTask(id,+extra||0);return;
        case 'dismiss':detail.close();return;
        case 'cancel':modal.close();return;
        case 'edit':edit(id);return;
        case 'register':register();return;
        case 'recolor':projectColors.edit(id);return;
        case 'link':register(id);return;
        case 'open':await rpc('open',{id,thread:extra});return;
        case 'new':{
            const text=await rpc('prompt',{id});
            popup('新对话接手',`
                <pre id="handoffText">${esc(text)}</pre>
                <label>已在 Codex 中打开的工作区（可选）<input name="workspace"></label>
                ${button('copyhandoff','copy','复制接手提示词','border','复制接手提示词','type="button"')}`,
                async data=>{await rpc('new',{id,workspace:data.workspace.trim()});},'打开新对话');
            return;
        }
        case 'copyhandoff':return copy(el('handoffText').textContent);
        case 'dir':case 'dataDir':case 'changelog':await rpc(a,{id});return;
        case 'backup': case 'export':notify('已保存到 '+await rpc(a));return;
        case 'signature':return copy(db.events.find(e=>e.id===id).signature);
        case 'url':return copy('codex://threads/'+v);
        case 'stop':popup("停止监测",`<p>将停止记录此对话对“${esc(task(id).title)}”的后续活动。已登记的事件、署名和对话链接会保留。再次登记需要重新授权。</p>`,()=>rpc('stop',{id,thread:extra}),'停止监测');return;
        case 'fold':if(collapsed.has(id))collapsed.delete(id);else collapsed.add(id);break;
        case 'day':reset();mapView.dayGrid();page='line';picked=v;period=14;end=day(v,6)>today()?today():day(v,6);break;
        case 'pick':picked=picked===v?'':v;break;
        case 'unpick':picked='';break;
        case 'prev':case 'next':case 'today':end=a==='today'?today():day(end,a==='prev'?-period:period); if(end>today())end=today();picked='';break;
    }
    render();
}
let drag=null,ignoreClick=0;
document.addEventListener('pointerdown',e=>{
    if(e.button===0&&e.target.closest('#grid'))drag={x:e.clientX,y:e.clientY};
});
document.addEventListener('pointerup',e=>{
    if(!drag)return;
    const m=drag;drag=null;const dx=e.clientX-m.x;
    if(Math.abs(dx)<35||Math.abs(dx)<Math.abs(e.clientY-m.y))return;
    ignoreClick=Date.now()+200;
    end=day(end,-Math.round(dx/45)*(period<=30?1:period===90?7:30));if(end>today())end=today();
    picked='';render();
});
document.addEventListener('pointercancel',()=>{drag=null});
main.addEventListener('wheel',e=>{
    if(e.ctrlKey||!e.target.closest('#grid')||!e.deltaY)return;
    e.preventDefault();
    const steps=[7,14,30,90,365];
    period=steps[Math.max(0,Math.min(4,steps.indexOf(period)+Math.sign(e.deltaY)))];
    picked='';render();
},{passive:false});
document.addEventListener('click',e=>{
    if(Date.now()<ignoreClick)return;
    const node=e.target.closest('[data-a]');if(node)act(node).catch(fail);
});
document.addEventListener('keydown',e=>{
    if(modal.open||detail.open)return;
    if(e.key==='Escape'&&q){q='';el('query').value='';render()}
    else if(e.key==='Escape'&&page==='line')mapView.back();
    if(e.key==='Enter'&&e.target.matches('div[data-a]'))act(e.target).catch(fail);
    if(e.ctrlKey&&e.key.toLowerCase()==='k'){e.preventDefault();el('query').focus();el('query').select()}
});
el('query').oninput=e=>{q=e.target.value.trim();main.scrollTop=0;render()};
main.onchange=e=>{
    const v=e.target.value;
    switch(e.target.id){
        case 'filter':filter=v;break;
        case 'period':period=+v;picked='';break;
        default:return;
    }
    render();
};
let lastDay=today();
async function sync(){
    if(!loaded||modal.open||document.hidden)return;
    const changed=lastDay!==today();
    if(changed){if(end===lastDay)end=today();lastDay=today()}
    await refresh(changed);
}
async function init(){
    document.body.classList.toggle('dark',localStorage.getItem('theme')==='dark');
    el('lens').innerHTML=ico('search');
    info=await rpc('info');preferences.init();await refresh(true);
    window.addEventListener('focus',()=>sync().catch(fail));
    setInterval(()=>sync().catch(fail),15000);
}
init().catch(fail);

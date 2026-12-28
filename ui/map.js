/* Timeline drill-down. Cards come from granted task/thread pairs, never from the
   filesystem, current conversation, activity hooks, or manual task notes. */
const mapView=(()=>{
    let mode=localStorage.getItem('timeline-mode')==='grid'?'grid':'map';
    let projectId=0, spacing=1, temporaryGrid=false;
    const isDiagram=()=>mode==='map'&&!temporaryGrid;
    const positions=new Map(), folded=new Set();
    const cmp=(a,b)=>a.at.localeCompare(b.at)||a.id-b.id;
    const fmt=at=>at.slice(0,10).replaceAll('-','.');
    const minTime=list=>list.filter(Boolean).sort()[0];
    let span='all',selectedYear='',custom=null,discardPosition=false;
    const presets=[['all','全部'],['7','近 7 天'],['30','近 30 天'],['90','近 90 天'],['year','全年'],['custom','自定义']];
    function windowDates(){
        const to=today();
        if(span==='all')return null;
        if(span==='custom')return custom;
        if(span==='year'){
            const y=selectedYear||to.slice(0,4);
            return {from:y+'-01-01',to:y+'-12-31'};
        }
        return {from:day(to,1-Number(span)),to};
    }
    function rangeTools(bounds){
        const choices=presets.map(([key,text])=>{
            const on=key===span;
            const label=on&&key==='custom'?periodLabel(bounds.from,bounds.to):text;
            return button('map:range:'+key,key==='custom'?'date':'',label,on?'on':'',text,
                `aria-pressed="${on}" ${key==='custom'?'aria-haspopup="dialog"':''}`);
        }).join('');
        let yearPicker='';
        if(span==='year'){
            const years=unique([today().slice(0,4),bounds.from.slice(0,4),...db.events.filter(e=>e.thread).map(e=>e.at.slice(0,4))]).sort().reverse();
            yearPicker=`<select id="mapYear" aria-label="年份">${years.map(y=>`<option value="${esc(y)}" ${bounds.from.startsWith(y)?'selected':''}>${esc(y)} 年</option>`).join('')}</select>`;
        }
        return `<div class="rangePicker" role="group" aria-label="时间范围">
            <b>时间范围</b><div class="rangeOptions">${choices}</div>${yearPicker}</div>`;
    }
    function applySpan(key){
        span=key;
        discardPosition=true;
        positions.clear();
        main.scrollTop=0;
        render();
        el('main').querySelector(`[data-a="map:range:${key}"]`)?.focus({preventScroll:true});
    }
    function chooseDates(){
        const current=custom||windowDates();
        const first=minTime(db.events.filter(e=>e.thread&&(!projectId||task(e.task)?.project_id===projectId)).map(e=>e.at))?.slice(0,10);
        const from=current?.from||first||day(today(),-29),to=current?.to||today();
        document.body.append(el('toast'));
        modal.oncancel=null;
        modal.innerHTML=`<div class="dialoghead"><b id="rangeTitle">自定义时间范围</b>${button('cancel','close','','icon','关闭')}</div>
          <form id="rangeForm" aria-labelledby="rangeTitle">
            <div class="body">
              <div class="cols">
                <label>开始日期<input type="date" name="from" value="${esc(from)}" min="0001-01-01" max="9999-12-31" required autofocus></label>
                <label>结束日期<input type="date" name="to" value="${esc(to)}" min="0001-01-01" max="9999-12-31" required></label>
              </div>
              <div id="validation" role="alert"></div>
            </div>
            <footer><button class="border" type="button" data-a="cancel">取消</button><button class="primary" type="submit">应用</button></footer>
          </form>`;
        const form=el('rangeForm');
        form.oninput=()=>{el('validation').textContent=''};
        form.onsubmit=e=>{
            e.preventDefault();
            const {from,to}=Object.fromEntries(new FormData(form));
            if(from>to){
                el('validation').textContent='结束日期不能早于开始日期';
                form.elements.to.focus();return;
            }
            custom={from,to};modal.close();applySpan('custom');
        };
        modal.showModal();
    }
    function group(tasks,bounds){
        const projects=new Map();
        for(const t of tasks){
            if(!t.links.length)continue;
            // Filter the task/thread pair before grouping. Backfilled events can precede registration.
            const events=bounds?t.events.filter(e=>{
                const date=e.at.slice(0,10);
                return date>=bounds.from&&date<=bounds.to;
            }):t.events;
            const matched=new Set(events.map(e=>e.thread));
            const links=t.links.filter(b=>matched.has(b.thread));
            if(!links.length)continue;
            const p=projects.get(t.project_id)||{id:t.project_id,name:t.project,category:t.category,tasks:[],threads:new Map()};
            projects.set(p.id,p);
            p.tasks.push(t);
            for(const b of links){
                const thread=p.threads.get(b.thread)||{key:b.thread,links:[],tasks:[],events:[]};
                thread.links.push(b);thread.tasks.push(t);
                if(b.thread_title)thread.title=b.thread_title;
                p.threads.set(b.thread,thread);
            }
            const known=new Set(links.map(l=>l.thread));
            for(const e of events){
                if(e.thread&&known.has(e.thread))p.threads.get(e.thread).events.push(e);
            }
        }
        for(const p of projects.values()){
            const threads=[...p.threads.values()];
            for(const c of threads){
                c.events.sort(cmp);
                c.first=c.events[0].at;
                c.last=c.events.at(-1).at;
                c.current=c.links.find(b=>!b.revoked);
                c.title ||= c.tasks.map(t=>t.title).join(' · ');
            }
            threads.sort((a,b)=>a.first.localeCompare(b.first)||a.key.localeCompare(b.key));
            const used=new Map();
            for(const c of threads){
                const title=c.title;
                const ordinal=(used.get(title)||0)+1;
                used.set(title,ordinal);
                if(ordinal>1)c.title+=` · ${ordinal}`;
            }
            p.threads=threads.sort((a,b)=>b.last.localeCompare(a.last));
            p.events=threads.flatMap(c=>c.events);
            p.first=minTime(threads.map(c=>c.first));
            p.live=threads.some(c=>c.current);
        }
        return [...projects.values()];
    }
    const tab=(id,icon,name,active)=>button(`map:${id}`,icon,name,active?'on':'',name,`aria-pressed="${active}"`);
    const label=(icon,value)=>`<span>${ico(icon,14)}${esc(value)}</span>`;
    const ellipsis=(cls,text)=>`<span class="${cls}" title="${esc(text)}">${esc(text)}</span>`;
    function projectPoint(p){
        const s=p.tasks.map(t=>t.state.status);
        const status=['blocked','ready','active','waiting','paused','done'].find(v=>s.includes(v))||'active';
        const tone=p.live?status:'paused';
        const summary=p.tasks.map(t=>t.title).join(' · ');
        return {
            at:p.first,headerOnly:true,tone,action:`map:project:${p.id}`,type:'project',label:p.name+'，查看对话时间线',
            body:`<span class="spread">${label('folder',p.category||'项目')}${p.live?badge(status):'<small>已停止监测</small>'}</span>
            ${ellipsis('mapTitle',p.name)}
            ${ellipsis('mapSummary',summary)}
            <span class="mapFoot">${label('talk',p.threads.length+' 条对话')}<small>${p.tasks.length} 项任务</small>${ico('right',15)}</span>`
        };
    }
    function eventPoint(e,showProject=false){
        const t=task(e.task),s=e.detail?.state?.status;
        const tone= e.kind==='status'&&s ? s : e.kind;
        const labelText=e.kind==='join'?'加入监测':e.kind==='leave'?'停止监测':kinds[e.kind];
        const owner=showProject?t.project:(e.signature||t.title);
        const identity=showProject?[t.project,t.title,e.signature].filter(Boolean).join(' · '):owner;
        return {
            at:e.at,tone,action:`detail:${e.task}:${e.id}`,type:'event',label:[showProject?t.project:'',labelText,e.summary].filter(Boolean).join(' · '),
            body:`<span class="spread"><span class="mapKind"><i></i>${esc(labelText)}</span>${s?`<small>${statuses[s]}</small>`:''}</span>
            ${ellipsis('mapSummary',e.summary)}
            <span class="mapFoot"><span class="clip" title="${esc(identity)}">${esc(owner)}</span>${ico('right',14)}</span>`
        };
    }
    // Each card has a minimum horizontal slot on its side. Neighbouring dates
    // can share x-space vertically, including identical timestamps.
    function diagram(points,key,solo=false){
        if(!points.length)return empty('此对话尚无已登记的事件','talk');
        const sameDate=points[0].at.slice(0,10)===points.at(-1).at.slice(0,10);
        let lastEvent;
        const slots=points.map((p,i)=>{
            const above=i%2===0;
            const sameMinute=other=>other?.slice(0,16)===p.at.slice(0,16);
            const next=points[i+1]?.headerOnly?points[i+2]:points[i+1];
            const clock=p.at.slice(11,(sameMinute(lastEvent)||sameMinute(next?.at))?19:16);
            const date=fmt(p.at);
            const repeats=lastEvent&&fmt(lastEvent)===date;
            const text=(sameDate&&(lastEvent||next))?clock:repeats?`${date.slice(5)} ${clock}`:date;
            const elapsed=i?age(points[i-1].at)-age(p.at):0;
            if(!p.headerOnly)lastEvent=p.at;
            return `<div class="mapSlot ${above?'up':'down'} ${p.tone}">
                ${elapsed>1?`<span class="mapGap">+${elapsed} 天</span>`:''}
                <div class="mapBranch">
                    <svg viewBox="0 0 46 44" fill="none" preserveAspectRatio="none" aria-hidden="true">
                        <path d="M1 44V35C1 17 45 28 45 10V0" vector-effect="non-scaling-stroke"/>
                    </svg>
                </div>
                <i class="mapDot"></i>
                ${p.headerOnly?'':`<time title="${stamp(p.at)}" datetime="${esc(p.at)}">${esc(text)}</time>`}
                <button class="mapCard ${p.type}Card" data-a="${p.action}" aria-label="${esc(p.label)}">${p.body}</button>
            </div>`;
        }).join('');
        return `<div class="mapViewport ${solo?'projectMap':'eventMap'}" data-key="${key}" tabindex="0" aria-label="时间线">
            <div class="mapTrack" style="--spacing:${spacing}"><div class="mapAxis"></div>${slots}</div>
        </div>`;
    }
    function periodLabel(from,to){
        return fmt(from)===fmt(to)?fmt(from):fmt(from)+' — '+fmt(to);
    }
    function overview(projects){
        // One chronological stream regardless of the chosen range or how many projects matched.
        // Project headings introduce the first visible event, without adding a dated event.
        const byTask=new Map(),threads=new Set();
        for(const p of projects){
            for(const t of p.tasks)byTask.set(t.id,p);
            for(const c of p.threads)threads.add(c.key);
        }
        const records=projects.flatMap(p=>p.events).sort(cmp);
        const points=[],introduced=new Set();
        for(const e of records){
            const p=byTask.get(e.task);
            if(!introduced.has(p.id)){
                introduced.add(p.id);
                points.push(projectPoint(p));
            }
            points.push(eventPoint(e,projects.length>1));
        }
        return `<section class="mapPanel panel">
        <div class="mapBar"><div class="mapCounts"><b>${projects.length} 个项目</b><span>${threads.size} 条对话</span><span>${records.length} 条记录</span></div></div>
        ${diagram(points,'projects',true)}
        <div class="mapBottom"><span>${ico('date',15)} ${periodLabel(records[0].at,records.at(-1).at)}</span></div></section>`;
    }
    function conversations(p){
        return `<div class="mapTrail">${button('map:back','back','全部项目','border')}<b class="clip" title="${esc(p.name)}">${esc(p.name)}</b><span>${p.threads.length} 条对话</span></div>`+
        p.threads.map(c=>{
            const id=c.current?.task||c.links[0].task;
            const key='lane-'+p.id+'-'+c.key, closed=folded.has(key);
            const multiple=c.tasks.length>1;
            const active=c.links.filter(b=>!b.revoked).length;
            const name=!active?'已停止监测':active<c.links.length?'部分监测':'已登记';
            return `<section class="panel mapPanel threadLane">
                <div class="mapBar threadBar">
                    ${button('map:fold:'+key,closed?'right':'down','','icon',closed?'展开此对话':'收起此对话',`aria-expanded="${!closed}"`)}
                    <div class="threadName"><b class="clip" title="${esc(c.title)}">${esc(c.title)}</b>
                        <span class="clip">${name} · ${c.events.length} 条记录${multiple?' · '+c.tasks.length+' 项任务':''} · ${periodLabel(c.events[0]?.at||c.first,c.last)}</span>
                    </div>
                    ${jump(task(id),c.key,'原对话','border')}
                </div>
                ${closed?'':diagram(c.events.map(e=>eventPoint(e)),key)}
            </section>`;
        }).join('');
    }
    function view(ts){
        const grid=!isDiagram();
        const tabs=`<div class="mapTabs">${tab('diagram','map','导图',!grid)}${tab('grid','line','表格',grid)}</div>`;
        const head=title('时间线',tabs);
        if(grid)return head+`<div class="gridFilters">${filters()}</div>`+timelineGrid(ts);
        const bounds=windowDates();
        const projects=group(ts,bounds);
        const current=projects.find(p=>p.id===projectId);
        const top=`<div class="mapTools">${rangeTools(bounds)}
            <label class="mapScale"><span>节点间距</span>${select('mapSpace',{1:'紧凑',1.35:'标准',1.8:'宽松'},spacing)}</label></div>`;
        const noResults=bounds?`<div class="empty">${ico('date',26)}<span>此时间范围内暂无匹配记录</span>${button('map:range:all','','查看全部时间','plain')}</div>`:empty('暂无匹配的对话','talk');
        if(current)return head+top+conversations(current);
        const selected=bounds&&ts.find(t=>t.project_id===projectId);
        if(selected){
            const trail=`<div class="mapTrail">${button('map:back','back','全部项目','border')}<b class="clip">${esc(selected.project)}</b></div>`;
            return head+top+trail+noResults;
        }
        projectId=0;
        return head+top+(projects.length?overview(projects):noResults);
    }
    function reset(){
        projectId=0;temporaryGrid=false;
        discardPosition=true;
        positions.clear();
    }
    function back(){if(projectId){projectId=0;render();main.scrollTop=0;}}
    function action(v,extra){
        switch(v){
            case 'diagram':case 'grid':
                reset();mode=v==='grid'?'grid':'map';localStorage.setItem('timeline-mode',mode);break;
            case 'range':
                if(extra==='custom'){chooseDates();return}
                if(extra==='year'&&span!=='year')selectedYear='';
                applySpan(extra);return;
            case 'project':projectId=+extra;main.scrollTop=0;break;
            case 'back':back();return;
            case 'fold':if(folded.has(extra))folded.delete(extra);else folded.add(extra);break;
        }
        render();
    }
    function remember(){
        if(discardPosition){discardPosition=false;return}
        document.querySelectorAll('.mapViewport').forEach(v=>{
            const atEnd=v.scrollWidth>v.clientWidth+2&&v.scrollLeft+v.clientWidth>=v.scrollWidth-2;
            positions.set(v.dataset.key,atEnd?-1:v.scrollLeft);
        });
    }
    function restore(){
        document.querySelectorAll('.mapViewport').forEach(v=>{
            const left=positions.get(v.dataset.key)||0;
            v.scrollLeft=left===-1?v.scrollWidth:left;
            let start;
            v.onpointerdown=e=>{
                if(e.button===0&&e.pointerType!=='touch'&&e.target.closest('.mapTrack')&&v.scrollWidth>v.clientWidth){
                    start={x:e.clientX,left:v.scrollLeft};
                }
            };
            v.onpointermove=e=>{
                if(!start||!e.buttons)return;
                const dx=e.clientX-start.x;
                if(Math.abs(dx)<6&&!v.hasPointerCapture(e.pointerId))return;
                v.setPointerCapture(e.pointerId);
                v.scrollLeft=start.left-dx;ignoreClick=Date.now()+200;
            };
            v.onpointerup=v.onpointercancel=()=>{start=null};
        });
    }
    document.addEventListener('change',e=>{
        if(e.target.id==='mapYear'){selectedYear=e.target.value;applySpan('year')}
        if(e.target.id==='mapSpace'){spacing=+e.target.value;render();}
    });
    return {view,isDiagram,action,remember,restore,reset,back,dayGrid(){reset();temporaryGrid=true;}};
})();

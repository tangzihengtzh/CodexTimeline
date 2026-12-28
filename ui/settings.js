"use strict";
const preferences=(()=>{
    const row=(icon,label,control,more='')=>`<div class="prefRow">
        <div class="prefLabel">${ico(icon,18)}<div>${esc(label)}${more}</div></div>${control}</div>`;
    const toggle=(name,label)=>`<button class="switch" data-a="prefs:${name}" role="switch"
        aria-label="${label}" aria-checked="${!!info[name]}" ${info[name]===null?'disabled title="无法读取启动项"':''}></button>`;
    const directory=(icon,label,key,dir,open)=>row(icon,label,`<div class="row">
        ${button(open,'folder','','icon','打开'+label)}${button('prefs:pick:'+key,'','更改','border','更改'+label)}</div>`,
        `<div class="directory">${esc(dir)}</div>`);
    function view(){
        const dark=document.body.classList.contains('dark');
        return `<div class="preferences">
            ${title('设置',`<span class="version">Codex Timeline <b>v${esc(info.version)}</b></span>`)}
            <h2>通用</h2>
            <section class="panel">
                ${row('tray','关闭窗口时保留在系统托盘',toggle('tray','关闭窗口时保留在系统托盘'))}
                ${row('power','开机自启动',toggle('startup','开机自启动'))}
                ${row('sun','外观',`<div class="mapTabs small">
                    ${button('prefs:light','sun','浅色',dark?'':'on','浅色',`aria-pressed="${!dark}"`)}
                    ${button('prefs:dark','moon','深色',dark?'on':'','深色',`aria-pressed="${dark}"`)}</div>`)}
                ${row('monitor','界面缩放',`<div class="stepper">
                    ${button('prefs:less','minus','','icon','缩小',info.zoom<=70?'disabled':'')}
                    ${button('prefs:reset','',info.zoom+'%','','还原为 100%')}
                    ${button('prefs:more','add','','icon','放大',info.zoom>=160?'disabled':'')}</div>`)}
            </section>
            <h2>存储</h2>
            <section class="panel">
                ${directory('log','日志目录','logs',info.logs,'logDir')}
                ${directory('database','数据库目录','data',info.home,'dataDir')}
                <button class="prefRow drill" data-a="page:manage"><span class="prefLabel">${ico('folder',18)}数据管理</span>${ico('right',16)}</button>
            </section></div>`;
    }
    function manage(){
        const counts=`${unique(db.tasks.map(t=>t.project_id)).length} 个项目 · ${db.tasks.length} 个任务 · ${db.events.length} 条记录`;
        return `<div class="preferences">
            <div class="row heading">${button('page:settings','back','','border','返回设置')}<h1>数据管理</h1></div>
            <section class="panel">
                ${row('database','数据库备份',button('backup','download','立即备份','border'))}
                ${row('download','导出记录',button('export','download','导出 JSON','border'))}
            </section>
            <section class="panel danger">
                ${row('trash',counts,button('prefs:clear','','清空数据库','border destructive'))}
            </section></div>`;
    }
    // The WebView owns the scale so the dialogs, viewport and CSS breakpoints stay in sync.
    let desired=100,scaling=false;
    async function scale(delta){
        desired=delta===0?100:Math.max(70,Math.min(160,desired+delta));
        if(scaling)return;
        scaling=true;
        try{
            while(info.zoom!==desired){
                const percent=desired;
                const saved=await rpc('zoom',{percent});
                if(saved.zoom!==percent)throw Error('无法应用缩放');
                info.zoom=percent;
                if($('.stepper')){
                    $('[data-a="prefs:reset"]').textContent=percent+'%';
                    $('[data-a="prefs:less"]').disabled=percent<=70;
                    $('[data-a="prefs:more"]').disabled=percent>=160;
                }
            }
        }catch(e){desired=info.zoom;fail(e)}
        finally{scaling=false}
    }
    function init(){
        info.zoom=info.zoom||100;
        desired=info.zoom;
        document.addEventListener('wheel',e=>{
            if(!e.ctrlKey||!e.deltaY)return;
            e.preventDefault();
            scale(-10*Math.sign(e.deltaY));
        },{capture:true,passive:false});
        document.addEventListener('keydown',e=>{
            if(!e.ctrlKey||e.altKey)return;
            const delta={'=':10,'+':10,'-':-10,'0':0}[e.key];
            if(delta!==undefined){e.preventDefault();scale(delta)}
        },true);
    }
    function confirmDialog(name,body,label,submit,danger=false){
        document.body.append(el('toast'));
        modal.oncancel=null;
        modal.innerHTML=`<div class="dialoghead"><b>${name}</b>${button('cancel','close','','icon','关闭')}</div>
            <form><div class="body">${body}</div><footer>
            <button type="button" class="border" data-a="cancel" autofocus>取消</button>
            <button type="submit" class="primary ${danger?'destructive':''}">${label}</button></footer></form>`;
        modal.showModal();
        const form=modal.querySelector('form');
        form.onsubmit=e=>{
            e.preventDefault();
            const data=Object.fromEntries(new FormData(form));
            modal.oncancel=null;
            modal.close();
            submit(data).catch(fail);
        };
        return form;
    }
    async function verify(){
        const code=await rpc('beginClear');
        const form=confirmDialog('确认清空数据库',`
            <div class="challenge">验证码 <b>${esc(code)}</b></div>
            <label>输入上方六位数字<input name="code" inputmode="numeric" pattern="[0-9]{6}" maxlength="6" required autocomplete="off"></label>`,
            '确认清空',async data=>{
                const backup=await rpc('clearData',{code:data.code});
                reset();category='';collapsed.clear();mapView.reset();selected=focusEvent=0;
                await refresh(true);
                notify('数据库已清空，备份位于 '+backup);
            },true);
        const confirm=form.querySelector('[type=submit]');
        confirm.disabled=true;
        form.elements.code.oninput=e=>{confirm.disabled=e.target.value!==code};
        form.elements.code.focus();
        modal.oncancel=()=>rpc('cancelClear').catch(fail);
        for(const b of modal.querySelectorAll('[data-a=cancel]'))b.onclick=()=>rpc('cancelClear').catch(fail);
    }
    async function choose(key){
        const result=await rpc('pick',{kind:key});
        if(!result)return;
        if(key==='logs'){
            info=result;
            render();
        }else if(result!==info.home){
            confirmDialog('迁移数据库',`<div class="transfer">${esc(info.home)}${ico('down')}${esc(result)}</div>
                迁移前会在原目录备份。校验通过后，工作台和命令行将切换到新目录。`,
                '确认迁移',async()=>{
                    const moved=await rpc('migrate',{path:result});
                    info=moved.info;
                    await refresh(true);
                    notify('数据库已迁移，备份位于 '+moved.backup);
                });
        }
    }
    async function action(key,extra,node){
        switch(key){
            case 'tray':case 'startup':
                node.disabled=true;
                try{
                    info=await rpc(key,{enabled:!info[key]});
                    node.setAttribute('aria-checked',String(info[key]));
                }finally{node.disabled=false}
                break;
            case 'light':case 'dark':
                document.body.classList.toggle('dark',key==='dark');
                localStorage.setItem('theme',document.body.className);
                render();break;
            case 'less':return scale(-10);
            case 'more':return scale(10);
            case 'reset':return scale(0);
            case 'pick':return choose(extra);
            case 'clear':
                if(page!=='manage'||q)return;
                confirmDialog('清空数据库？',
                    `将删除所有项目、任务、关联对话和进度记录。清空前会自动备份，Codex 中的原始对话不受影响。`,
                    '继续验证',verify,true);
                break;
        }
    }
    return {view,manage,action,init};
})();

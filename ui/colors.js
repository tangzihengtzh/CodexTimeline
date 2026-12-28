"use strict";
// Color is a project attribute. Only validated hex digits reach inline styles.
const projectColors=(()=>{
    const palette=['5276D4','0E9F86','DD842C','9160CE','DA5675','188EBA','759638','B66B4C'];
    function normalize(value){
        const raw=String(value??'').trim().replace(/^rgb\((.*)\)$/i,'$1');
        return /^0x[0-9a-f]{6}$/i.test(raw)?'0x'+raw.slice(2).toUpperCase():'';
    }
    const css=value=>'#'+(normalize(value).slice(2)||palette[0]);
    function field(){
        return '<div class="colorField"><label for="rgbValue">项目颜色</label><div class="colorControls">'+
            '<div class="customColor"><input id="colorWell" type="color" aria-label="自定义项目颜色" title="自定义项目颜色">'+
            '<input id="rgbValue" name="color" placeholder="0x123456" autocomplete="off" spellcheck="false" required></div>'+
            '<div class="swatches">'+palette.map(hex=>'<button type="button" style="--swatch:#'+hex+'" title="0x'+hex+
                '" aria-label="0x'+hex+'" data-rgb="0x'+hex+'"></button>').join('')+'</div></div></div>';
    }
    function bind(initial=''){
        const text=el('rgbValue'),well=el('colorWell'),swatches=modal.querySelector('.swatches');
        function update(){
            const rgb=normalize(text.value);
            text.setCustomValidity(rgb?'':'请选择项目颜色或输入六位 RGB，例如 0x123456');
            well.value=css(rgb);
            well.parentElement.classList.toggle('unpicked',!rgb);
            for(const b of swatches.children)b.setAttribute('aria-pressed',String(b.dataset.rgb===rgb));
        }
        function set(value,locked=false){
            text.value=value;
            text.readOnly=well.disabled=swatches.hidden=locked;
            update();
        }
        text.oninput=update;
        text.onchange=()=>{text.value=normalize(text.value)||text.value};
        well.oninput=()=>set('0x'+well.value.slice(1).toUpperCase());
        swatches.onclick=e=>{if(e.target.dataset.rgb)set(e.target.dataset.rgb)};
        set(initial);
        return set;
    }
    function registration(){
        const {root,project,category,color}=el('form').elements;
        const set=bind();
        const pathKey=path=>path.trim().replaceAll('/','\\').replace(/^\\\\\?\\/,'').replace(/\\+$/,'').toLowerCase();
        let matched,draft;
        root.oninput=()=>{
            const key=pathKey(root.value);
            const found=key&&db.tasks.find(t=>pathKey(t.root)===key);
            if(found){
                if(!matched)draft=[project.value,category.value,color.value];
                project.value=found.project;
                category.value=found.category;
                set(found.color,true);
            }else if(matched){
                [project.value,category.value]=draft;
                set(draft[2]);
            }
            project.readOnly=category.readOnly=!!found;
            matched=found;
        };
    }
    function edit(id){
        const t=db.tasks.find(t=>t.project_id===id);
        if(!t)return;
        popup('项目颜色 · '+t.project,field(),data=>rpc('projectColor',{
            project_id:id,previous:t.color,color:normalize(data.color)
        }));
        bind(t.color);
    }
    function control(t){
        const code=normalize(t.color);
        return button('recolor:'+t.project_id,'',code,'projectColor','修改项目颜色 · '+t.project+' #'+t.project_id,
            'style="--swatch:'+css(code)+'"');
    }
    return {css,field,registration,edit,control,normalize};
})();

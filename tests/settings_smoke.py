"""Settings, zoom and modal workflow against synthetic desktop messages. No native settings are touched."""
import json
import sys
from pathlib import Path
from playwright.sync_api import sync_playwright

ROOT=Path(__file__).resolve().parents[1]
DAY="2026-12-28T10:00:00+08:00"
sample={"tasks":[],"events":[],"bindings":[]}
for i,(name,category) in enumerate([("工具开发","开发工具"),("采集板验证","嵌入式"),("资料整理","文档")],1):
    th=f"00000000-0000-4000-8000-{i:012d}"
    state=dict(status="active",next="联调",follow_up="",resume="",reason="",unresolved="")
    sample["tasks"].append(dict(id=i,title="测试任务",category=category,project_id=i,project=name,
        root="E:\\Example",state=state,changed=DAY,progress=DAY,file=DAY,created=DAY,rev=1))
    sample["bindings"].append(dict(task=i,thread=th,granted=DAY,revoked=None))
    sample["events"].append(dict(task=i,id=i,thread=th,summary="样例进展",at=DAY,kind="progress",detail={"state":state}))
with sync_playwright() as pw:
    browser=pw.chromium.launch()
    p=browser.new_page(viewport={"width":1240,"height":800})
    p.set_default_timeout(2800)
    errors=[]
    p.on("pageerror",lambda e:errors.append(str(e)))
    p.route("http://timeline.localhost/**",lambda r:r.fulfill(path=ROOT/"ui"/(r.request.url.split("/")[-1] or "index.html")))
    p.add_init_script(r"""
        window.calls=[];
        window.prefs={home:"D:\\Timeline\\Data",logs:"D:\\Timeline\\Logs",tray:false,startup:false,zoom:100,version:"0.3.0"};
        window.ipc={postMessage(raw){
            const r=JSON.parse(raw);
            calls.push(r);
            let data=null,error=null;
            switch(r.action){
              case 'info':data=prefs;break;
              case 'load':data=fixture;break;
              case 'startup':case 'tray':prefs[r.action]=r.enabled;data=prefs;break;
              case 'zoom':prefs.zoom=r.percent;data=prefs;break;
              case 'pick':
                if(r.kind==='data')data="D:\\存储\\新位置";
                if(r.kind==='logs'){prefs.logs="D:\\日志";data=prefs}
                if(r.kind==='project')data="D:\\项目路径";
                break;
              case 'migrate':prefs.home=r.path;data={info:prefs,backup:'backup.db'};break;
              case 'beginClear':data="056789";break;
              case 'clearData':if(r.code!=="056789")throw Error("invalid code");
                window.fixture={tasks:[],events:[],bindings:[]};data='safety.db';break;
            }
            window.reply(r.seq,structuredClone({data,error}));
        }};
        window.fixture="""+json.dumps(sample))
    p.goto("http://timeline.localhost/")
    def click(act):
        p.locator(f'[data-a="{act}"]').first.click()
    def layout():
        assert p.evaluate("""main.scrollWidth<=main.clientWidth && [...document.querySelectorAll('.preferences .prefRow')]
            .every(row=>row.scrollWidth<=row.clientWidth)"""),p.evaluate("[page, main.scrollWidth,main.clientWidth]")
    def capture(name):
        if "--preview" in sys.argv:
            (ROOT/"releases").mkdir(exist_ok=True)
            p.mouse.move(0,0)
            p.wait_for_timeout(180)
            p.screenshot(path=ROOT/"releases"/(name+".png"))
    def wheel(target,delta,expected):
        p.locator(target).first.hover()
        p.keyboard.down("Control")
        try:
            p.mouse.wheel(0,delta)
            p.wait_for_function("v=>prefs.zoom===v",arg=expected)
        finally:
            p.keyboard.up("Control")
    click("page:folder")
    assert not p.locator("#crumb,.local,[data-a='page:database']").count()
    assert not any(label in p.locator("body").inner_text() for label in ["工作区","本地存储","数据与接入","v0.3.0"])
    click("register")
    click("browseProject")
    assert p.locator("[name='root']").input_value()=="D:\\项目路径"
    wheel("#modal input[name=title]",-100,110)
    click("cancel")
    click("page:line");click("map:grid")
    wheel("#grid",100,100)
    assert p.locator("#period").input_value()=="14"
    p.mouse.wheel(0,100)
    p.wait_for_function("document.querySelector('#period').value==='30'")
    click("map:diagram")
    wheel(".mapViewport",-100,110)
    click("page:settings")
    assert "清空" not in p.locator("main").inner_text()
    p.keyboard.press("Control+0")
    p.wait_for_function("prefs.zoom===100")
    click("prefs:tray")
    assert p.locator("[data-a='prefs:tray']").get_attribute("aria-checked")=="true"
    capture("demo-settings")
    click("prefs:startup")
    assert p.evaluate("prefs.startup")
    click("prefs:dark")
    assert p.evaluate("document.body.classList.contains('dark')")
    click("prefs:light")
    click("prefs:pick:logs")
    assert "D:\\日志" in p.locator("main").inner_text()
    click("prefs:pick:data");click("cancel")
    assert not p.evaluate("calls.some(r=>r.action==='migrate')")
    click("prefs:pick:data")
    p.click("#modal [type=submit]")
    assert "D:\\存储\\新位置" in p.locator("main").inner_text()
    for _ in range(7):
        p.keyboard.press("Control+=")
    assert p.evaluate("prefs.zoom")==160
    p.keyboard.press("Control+-")
    assert p.evaluate("prefs.zoom")==150
    click("prefs:reset")
    assert p.evaluate("prefs.zoom")==100
    for width,height in [(820,530),(715,460),(531,350)]:
        p.set_viewport_size({"width":width,"height":height})
        for tab in ("settings","home","folder","line","wait"):
            click("page:"+tab)
            layout()
    click("page:settings");click("page:manage")
    layout()
    click("prefs:clear")
    assert not p.locator("[name=code]").count()
    p.click("#modal [type=submit]")
    p.fill("[name=code]","000000")
    assert p.locator("#modal [type=submit]").is_disabled()
    p.keyboard.press("Escape")
    p.wait_for_function("calls.some(r=>r.action==='cancelClear')")
    assert not p.evaluate("calls.some(r=>r.action==='clearData')")
    click("prefs:clear");p.click("#modal [type=submit]")
    p.fill("[name=code]","056789")
    p.click("#modal [type=submit]")
    assert p.evaluate("calls.filter(r=>r.action==='clearData').length")==1
    click("page:home")
    assert "暂无项目" in p.locator("main").inner_text()
    assert not errors,errors
    browser.close()
    print("PASS: compact layout, Ctrl+wheel with dialogs/grid/map, normal wheel, zoom limits, folder picker, tray, startup, move/cancel, two-step verification and abort")

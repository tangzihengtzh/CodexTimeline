"""Exercise both map levels with synthetic data only. Optional --preview saves example UI."""
from datetime import date, timedelta
import json
from pathlib import Path
import sys
from playwright.sync_api import sync_playwright

ROOT=Path(__file__).resolve().parents[1]
PREVIEW=ROOT/"target"/"map-preview"
PREVIEW.mkdir(exist_ok=True,parents=True)
data=dict(tasks=[],events=[],bindings=[])
def at(age):
    return (date.today()-timedelta(days=age)).isoformat()+"T12:00:00+08:00"

def task(i,p,name,title,category,status,days):
    state=dict(status=status,next="",reason="",resume="",unresolved="",follow_up="")
    data["tasks"].append(dict(id=i,project_id=p,project=name,color=['','0x0E9F86','0xDD842C','0x5276D4','0xDA5675','0x9160CE'][p],title=title,category=category,root="E:\\Example",
        state=state,rev=1,created=at(120),progress=at(days),file=at(days),changed=at(days),commit=None))

def thread(t,key,title,records,revoked=False):
    th=f"00000000-0000-4000-8000-{key:012d}"
    data["bindings"].append(dict(task=t,thread=th,thread_title=title,granted=at(records[0][0]),activity=None,revoked=at(1) if revoked else None))
    for d,k,text in records:
        data["events"].insert(0,dict(id=len(data["events"])+1,task=t,thread=th,at=at(d),kind=k,summary=text,detail={},signature=None,commit=None))
    return th

task(1,1,"高速采集系统","连续采集验证","FPGA","active",0)
first=thread(1,1,"AXI DMA · 连续采集调试",[(35,"join","登记连续采集丢包问题"),(28,"decision","保留环形队列，先检查缓存同步逻辑。"),(16,"progress","复现了满速采集下的偶发丢包。"),(4,"progress","修正缓存同步顺序，重新打包固件。"),(0,"progress","完成 24 小时连续采集，未出现丢包。")])
second=thread(1,2,"实板联调与测试反馈",[(26,"join","登记实板联调"),(15,"progress","完成低速模式测试，记录首轮基准。"),(3,"status","等待客户回传满速验证日志。")])
task(2,2,"小型化电源模块","温升验证","硬件","waiting",26)
thread(2,3,None,[(68,"join","供电测试"),(26,"progress","完成原理图评审，等待首批样板回板。")])
task(3,3,"波形分析工具","波形渲染","桌面应用","done",17)
thread(3,4,"曲线渲染",[(54,"join","登记"),(17,"progress","优化长时波形渲染，完成回归验证。")])
task(4,4,"工业网关","设备接入","嵌入式","blocked",11)
thread(4,5,None,[(43,"join","登记"),(11,"progress","定位到串口初始化异常，待硬件复测。")])
task(5,5,"日志诊断工具","测试反馈","桌面应用","ready",6)
thread(5,6,"日志解析",[(39,"join","登记"),(6,"progress","已收到现场日志，可以继续复现。")])
task(6,1,"高速采集系统","驱动联调","FPGA","done",7)
thread(6,2,"实板联调与测试反馈",[(21,"join","登记驱动测试"),(7,"progress","驱动联调通过，测试报告已归档。")],True)
data["events"].append(dict(id=500,task=1,thread=None,at=at(0),kind="note",summary="手动备注不属于对话",detail={}))
data["events"].append(dict(id=501,task=1,thread="unknown",at=at(0),kind="progress",summary="未登记",detail={}))

with sync_playwright() as pw:
    browser=pw.chromium.launch(ignore_default_args=["--hide-scrollbars"])
    page=browser.new_page(viewport={"width":1340,"height":850},locale="zh-CN")
    errors=[]
    page.on("pageerror",lambda e:errors.append(str(e)))
    page.set_default_timeout(3000)
    page.route("http://timeline.localhost/**",lambda r:r.fulfill(path=ROOT/"ui"/(r.request.url.split("/")[-1] or "index.html")))
    page.add_init_script("""window.ipc={postMessage(raw){
        let req=JSON.parse(raw); window.last=req;
        const data=req.action==='load'?structuredClone(fixture):req.action==='info'?{version:'0.2.0'}:null;
        window.reply(req.seq,{data});
    }};window.fixture="""+json.dumps(data))
    page.goto("http://timeline.localhost/")
    click=lambda action:page.locator('[data-a="'+action+'"]').first.click()
    def capture(name):
        if '--preview' in sys.argv:
            page.mouse.move(0,0)
            page.screenshot(path=PREVIEW/(name+".png"))
    def valid():
        assert not errors,errors
        assert page.evaluate("main.scrollWidth<=main.clientWidth")
        assert page.evaluate("""[...document.querySelectorAll('.mapViewport')].every(v=>{
            const boxes=[...v.querySelectorAll('.mapCard')].map(n=>n.getBoundingClientRect());
            const {top,bottom}=v.getBoundingClientRect();
            return boxes.every((b,i)=>b.top>=top&&b.bottom<=bottom&&
                boxes.slice(i+1).every(c=>c.left>=b.right||c.top>=b.bottom||c.bottom<=b.top));
        })"""),"card overlap or vertical clip"
    click("page:line")
    assert page.locator(".projectCard").count()==5,errors
    assert page.locator(".projectMap .eventCard").count()==11
    assert page.locator(".projectMap .up").count()==8
    assert page.locator(".projectMap .down").count()==8
    assert page.locator(".projectMap time").last.get_attribute("datetime")==at(0)
    assert not page.locator(".mapSlot.join,.mapSlot.leave").count()
    valid();capture("projects")
    page.evaluate("""async()=>{fixture.bindings.push({...fixture.bindings[0],task:2});await refresh(true)}""")
    assert "6 条对话" in page.locator(".mapBar").inner_text()
    page.evaluate("""async()=>{fixture.bindings.pop();await refresh(true)}""")
    assert page.locator(".projectMap time").first.get_attribute("datetime")==at(28)
    assert page.locator(".projectMap .eventCard").count()==11
    assert not page.locator(".mapControls, #stale, #filter").count()
    page.locator('[data-a="map:project:1"]').dblclick()
    assert page.locator(".threadLane").count()==2
    assert page.locator(".eventCard").count()==7
    assert page.locator(".threadName").last.inner_text().find("部分监测")>=0
    assert not page.locator("main").get_by_text("手动备注不属于对话").count()
    assert not page.locator("main").get_by_text("未登记").count()
    valid();capture("threads")
    page.locator(".threadBar .border").last.click()
    assert page.evaluate("last.thread")==second and page.evaluate("last.id")==1
    page.locator('[data-a="detail:1:7"]').dblclick()
    page.locator("#detail footer .primary").click()
    assert page.evaluate("last.thread")==second
    click("dismiss")
    page.locator(".threadBar button").first.click()
    assert page.locator(".eventMap").count()==1
    page.locator(".threadBar button").first.click()
    click("theme");page.select_option("#mapSpace","1.8")
    page.set_viewport_size({"width":833,"height":555});valid()
    assert page.locator(".eventMap").first.evaluate("v=>v.scrollWidth>v.clientWidth")
    page.keyboard.press("Escape");assert page.locator(".projectCard").count()==5
    valid()
    page.select_option("#mapSpace","1")
    click("map:grid");page.select_option("#filter","active")
    assert page.locator(".tlrow.parent").count()==1
    click("map:diagram")
    assert page.locator(".projectCard").count()==5
    assert not page.locator("#filter").count()
    page.locator('[data-a="cat"][data-value="FPGA"]').click()
    assert page.locator(".projectCard").count()==1
    assert page.locator(".projectMap .eventCard").count()==7
    valid()
    page.locator('[data-a="map:project:1"]').dblclick();assert page.locator(".eventCard").count()==7
    page.evaluate("""async()=>{fixture.bindings[0].revoked='2026-01-01T00:00:00+08:00';await refresh(true)}""")
    assert '已停止监测' in page.locator(".threadName").first.inner_text()
    page.evaluate("""async()=>{fixture.events.forEach(e=>e.at=fixture.tasks[0].progress);
        fixture.bindings[0].thread_title='较长的对话标题'.repeat(12);await refresh(true)}""")
    valid()
    # Consent changes are audit entries, even for a newly registered task without progress.
    page.keyboard.press("Escape")
    page.evaluate("""async()=>{
        fixture.tasks=fixture.tasks.slice(0,1);
        fixture.bindings=fixture.bindings.slice(0,1);
        const base=fixture.events.find(e=>e.id===1);
        fixture.events=[base,{...base,kind:'leave',id:2}];
        await refresh(true);
    }""")
    assert page.locator(".mapCard").count()==1 and not page.locator(".mapSlot time").count()
    assert '0 条记录' in page.locator(".mapCounts").inner_text()
    page.locator(".projectCard").dblclick()
    assert page.locator(".threadLane .empty").count()==1
    click("map:back")
    # A kickoff shares its project heading. Project history must never open a guessed chat.
    page.evaluate("""async dates=>{
        const base=fixture.events[0];
        fixture.events=[
            {...base,id:5,kind:'progress',at:dates[2],summary:'提升聚焦效果',detail:{milestone:'本轮改动'}},
            {...base,id:4,kind:'history',at:dates[1],summary:'发布源码',thread:null,
             detail:{scope:'project',milestone:'GitHub 提交',commit:'b'.repeat(40),signature:'Submit_20000101_0000'}},
            {...base,id:3,kind:'progress',at:dates[0],summary:'建立工作台',
             detail:{project_start:true,milestone:'立项'}},
            ...fixture.events
        ];
        await refresh(true);
    }""",[at(3),at(2),at(1)])
    assert page.locator(".projectMap .mapCard").count()==3
    assert "立项" in page.locator(".projectCard").inner_text()
    assert page.locator(".eventCard .mapKind").all_inner_texts()==["GitHub 提交","本轮改动"]
    assert page.locator(".projectMap time").evaluate_all("ts=>ts.map(t=>t.dateTime)")==[at(3),at(2),at(1)]
    assert "3 条记录" in page.locator(".mapCounts").inner_text()
    page.locator(".projectCard").dblclick()
    assert page.locator(".threadLane .mapCard").count()==2
    assert page.locator(".projectLane .mapCard").count()==1
    page.locator(".projectLane .mapCard").dblclick()
    assert 'Submit_20000101_0000' in page.locator("#evt4.highlight").inner_text()
    assert not page.locator('#evt4 [data-a^="open:"], #detail footer [data-a^="open:"]').count()
    assert page.locator("#detail .events article").count()==3
    click("dismiss")
    click("map:range:custom")
    for key in ("from","to"):
        page.fill(f"#rangeForm [name={key}]",at(2)[:10])
    page.click("#rangeForm [type=submit]")
    assert not page.locator(".threadLane").count()
    assert page.locator(".projectLane .mapCard").count()==1
    click("map:back")
    assert "1 条记录" in page.locator(".mapCounts").inner_text()
    click("map:range:all")
    page.evaluate("""async()=>{fixture.tasks=[];fixture.events=[];fixture.bindings=[];await refresh(true)}""")
    assert page.locator("main .empty").count()==1
    assert not errors,errors
    print("PASS: branches, project and thread isolation, cross-task grouping, date ordering, active/revoked, correct chat, responsive layout, empty state, consent audit, kickoff, project-only history")
    browser.close()

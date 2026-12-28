"""Optional isolated renderer test. Uses an in-memory IPC fixture and headless Chromium."""
from datetime import date, timedelta
from pathlib import Path
from playwright.sync_api import sync_playwright

UI=Path(__file__).resolve().parents[1]/"ui"
DAY=date.today()
data={"tasks":[],"bindings":[],"events":[]}
names=["数据采集","嵌入式 Linux","协议工具","交付验证"]
def at(age):
    return (DAY-timedelta(days=age)).isoformat()+"T12:00:00+08:00"

for i,status in enumerate(["active","waiting","blocked","paused","ready","done"],1):
    group=(i-1)%4
    state=dict(status=status,next="验证数据",reason="等待日志",resume="收到日志",unresolved="",follow_up=at(1)[:10] if i==2 else "")
    data["tasks"].append(dict(id=i,project_id=group+1,project=names[group],title=f"任务{i}",category="研发",root="E:\\Example",state=state,rev=1,created=at(45),progress=at(i),file=at(i),changed=at(i),commit=None))
    th=f"00000000-0000-4000-8000-{i:012d}"
    data["bindings"].append(dict(task=i,thread=th,granted=at(45),activity=at(i),revoked=None))
    data["events"].append(dict(id=i,task=i,thread=th,at=at(i),kind="commit" if i==1 else "progress",summary="已核对样本 <b>指标</b>",detail=dict(state=state,files=[]),signature="Submit_20000101_0000" if i==1 else None,commit="a"*40 if i==1 else None))

with sync_playwright() as pw:
    browser=pw.chromium.launch()
    p=browser.new_page(viewport={"width":1240,"height":800})
    errors=[]
    p.on("pageerror",lambda e: errors.append(str(e)))
    p.route("http://timeline.localhost/**",lambda r:r.fulfill(path=UI/(r.request.url.split("/")[-1] or "index.html")))
    p.add_init_script("""window.ipc={postMessage(raw){
      const req=JSON.parse(raw); window.last=req;
      const data=req.action==='load'?window.fixture:req.action==='info'?{version:"test",home:"test",agents:"guide",cli:"progress.exe"}:req.action==='prompt'?'handoff #1':null;
      window.reply(req.seq,{data});
    }};window.fixture="""+__import__("json").dumps(data))
    p.goto("http://timeline.localhost/")
    p.set_default_timeout(2500)
    click=lambda act:p.locator('[data-a="'+act+'"]').first.click()
    def layout():
        assert p.evaluate("main.scrollWidth<=main.clientWidth"),"overflow"
    assert p.locator(".taskrow:not(.th)").count()==6,errors
    assert p.locator(".numbers .big").inner_text().startswith("4")
    assert not p.get_by_text("指标",exact=True).count()
    layout()
    click("page:line")
    assert p.locator(".projectCard").count()==4,errors
    p.locator('[data-a="map:project:1"]').dblclick()
    assert p.locator(".threadLane").count()==2
    click("map:back")
    click("map:grid")
    assert p.locator(".tlrow.child").count()==6
    click("fold:1")
    assert p.locator(".tlrow.child").count()==4
    for period in [7,30,90,365,14]:
        p.select_option("#period",str(period))
        layout()
    click("prev");click("today")
    p.locator(".dates button").first.click()
    assert p.locator('[data-a="unpick"]').count()
    click("page:wait")
    assert p.locator(".work").count()==3
    click("detail:2");click("edit:2")
    p.fill("[name=summary]","收到反馈")
    p.select_option("#status","ready")
    p.click("#modal [type=submit]")
    assert p.evaluate("last.action")== "load"
    click("dismiss")
    p.fill("#query","Submit_20000101_0000")
    assert p.locator(".taskrow:not(.th)").count()==1
    click("detail:1:1")
    assert p.locator("#detail .signature").count()==2
    p.locator("#detail footer .primary").click()
    assert p.evaluate("last.action==='open' && last.id===1 && last.thread===fixture.bindings[0].thread")
    click("new:1")
    assert p.locator("#handoffText").inner_text()=="handoff #1"
    assert p.locator("[name=workspace]").input_value()==""
    click("cancel")
    click("dismiss");click("clear");click("page:settings")
    assert "vtest" in p.locator(".version").inner_text()
    assert "清空" not in p.locator("#main").inner_text()
    click("page:manage");click("prefs:clear")
    assert "继续验证" in p.locator("#modal").inner_text()
    click("cancel")
    p.click("main [data-a='page:settings']")
    click("prefs:dark")
    assert p.evaluate("document.body.classList.contains('dark')")
    p.set_viewport_size({"width":836,"height":550})
    for tab in ["home","line","wait","folder","settings"]:
        click("page:"+tab)
        layout()
    click("page:home");click("register")
    assert not p.locator("input[name=consent]").is_checked()
    assert p.locator("input[name=consent]").evaluate("e=>e.required")
    assert not errors,errors
    browser.close()
    print("PASS: overview, timeline, fold, range, follow-ups, edit, search, signature, jump IPC, preferences, dark mode, compact layout, consent")

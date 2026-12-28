"""Synthetic desktop messages. Test actual pointer interactions, color inputs and CSS."""
import json
from pathlib import Path
import sys
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[1]
DATA = {"tasks": [], "bindings": [], "events": []}
DATE = "2026-12-28T12:00:00+08:00"


def add(task, project, name, title, color, status, events):
    state = dict(status=status, next="继续验证", follow_up="", reason="", resume="", unresolved="")
    DATA["tasks"].append(dict(id=task, project_id=project, project=name, title=title, color=color,
                              root=f"D:\\Test\\{project}", category="开发工具", state=state, rev=1,
                              changed=DATE, progress=DATE, created=DATE, file=None, commit=None))
    key = f"00000000-0000-4000-8000-{task:012d}"
    DATA["bindings"].append(dict(task=task, thread=key, granted=DATE, revoked=None, thread_title=title))
    for day, kind, msg in events:
        DATA["events"].append(dict(id=100+day, task=task, kind=kind, summary=msg, thread=key,
                                   detail={"state": state}, at=f"2026-12-{day:02d}T12:00:00+08:00"))


add(1, 17, "波形分析工具", "实时渲染", "0x5276D4", "active",
    [(1, "join", "登记波形预览任务"), (5, "progress", "完成实时曲线和滚轮缩放。"), (19, "decision", "按屏幕像素宽度抽样。")])
add(2, 42, "数据看板", "异常检测", "0x5276D4", "waiting",
    [(3, "join", "登记告警联调任务"), (16, "status", "等待现场回传日志。")])
add(3, 17, "波形分析工具", "离线回放", "0x5276D4", "done",
    [(9, "history", "导入整段采样文件进行回放。"), (21, "progress", "验证回放定位和倍速播放。")])
DATA["events"].sort(key=lambda e: e["at"], reverse=True)

with sync_playwright() as pw:
    browser = pw.chromium.launch(ignore_default_args=["--hide-scrollbars"])
    p = browser.new_page(viewport={"width": 1880, "height": 875}, locale="zh-CN")
    p.set_default_timeout(3000)
    errors = []
    p.on("pageerror", lambda err: errors.append(str(err)))
    p.route("http://timeline.localhost/**", lambda r: r.fulfill(path=ROOT / "ui" / (r.request.url.split("/")[-1] or "index.html")))
    p.add_init_script(r"""window.calls=[];
        window.ipc={postMessage(raw){
            const r=JSON.parse(raw);calls.push(r);
            let data=null;
            if(r.action==='info')data={zoom:100};
            if(r.action==='load')data=structuredClone(fixture);
            if(r.action==='pick')data='D:\\test\\17\\';
            if(r.action==='projectColor'){
                for(const t of fixture.tasks)if(t.project_id===r.project_id)t.color=r.color;
            }
            window.reply(r.seq,{data});
        }};window.fixture=""" + json.dumps(DATA))
    p.goto("http://timeline.localhost/")

    def action(key):
        return p.locator(f'[data-a="{key}"]').first

    def shot(name):
        if "--preview" in sys.argv:
            p.mouse.move(0, 0)
            p.locator("#toast").wait_for(state="hidden", timeout=4500)
            p.screenshot(animations="disabled", path=ROOT / "target" / "map-preview" / (name+".png"))

    def focus(pid):
        p.mouse.move(0, 0)
        assert not p.locator("#detail").is_visible()
        assert p.locator('.projectMap .mapCard').count() == 7
        assert p.locator("#mapFocus").is_visible() == bool(pid)
        assert p.locator('.mapSlot').evaluate_all("""(slots,pid)=>slots.every(s=>{
            const card=s.querySelector('button'),on=+s.dataset.projectId===pid;
            const shadow=getComputedStyle(s.querySelector('.mapLift'),'::before');
            if(shadow.backgroundImage.includes('linear-gradient')!==on) return false;
            if(on && (shadow.pointerEvents!=='none' || !shadow.filter.includes('blur'))) return false;
            return card.getAttribute('aria-pressed')===String(on) &&
                +getComputedStyle(card).opacity===(pid && !on ? .4 : 1);
        })""", pid), pid

    def paint(pid, expected):
        colors = p.locator(f'.mapSlot[data-project-id="{pid}"]').evaluate_all("""slots=>slots.flatMap(s=>[
             getComputedStyle(s.querySelector('button'),'::before').backgroundColor,
             getComputedStyle(s.querySelector('.mapBranch')).color,
             getComputedStyle(s.querySelector('.mapDot')).borderColor])""")
        assert colors and set(colors) == {expected}, colors

    action("page:folder").click()
    action("register").click()
    rgb = p.locator('[name="color"]')
    assert rgb.input_value() == "" and rgb.evaluate("e=>e.required&&!e.checkValidity()")
    p.fill('[name="root"]', "D:\\New")
    p.fill('[name="project"]', "新项目")
    p.fill('[name="title"]', "驱动联调")
    p.fill('[name="thread"]', "codex://threads/00000000-0000-4000-8000-000000000099")
    p.check('[name="consent"]')
    for bad in ("", "0xAA", "#ABCDEF", "0xABCDEF00", "0xZZZZZZ"):
        rgb.fill(bad)
        p.click('#form [type="submit"]')
        assert not p.evaluate("calls.some(r=>r.action==='register')")
    p.click('[data-rgb="0x9160CE"]')
    assert rgb.input_value() == "0x9160CE"
    assert p.locator("#colorWell").input_value() == "#9160ce"
    shot("register")
    action("browseProject").click()
    assert rgb.input_value() == "0x5276D4" and not rgb.is_editable()
    assert p.locator('[name="project"]').input_value() == "波形分析工具"
    p.fill('[name="root"]', 'D:\\New')
    assert rgb.input_value() == "0x9160CE" and rgb.is_editable()
    assert p.locator('[name="project"]').input_value() == "新项目"
    rgb.fill("RGB(0x00abcd)")
    p.click('#form [type="submit"]')
    assert p.evaluate("calls.find(r=>r.action==='register').color") == "0x00ABCD"
    action("page:line").click()
    first, other = action("map:project:17"), action("map:project:42")
    evt = action("detail:3:109")
    focus(0)
    paint(17, "rgb(82, 118, 212)")
    paint(42, "rgb(82, 118, 212)")
    first.click()
    focus(17)
    assert p.locator('.focused').count() == 5
    assert p.locator('.subdued').count() == 2
    other.click()
    focus(42)
    evt.locator('.mapSummary').click()
    focus(17)
    p.evaluate("refresh(true)")
    focus(17)
    p.keyboard.press("Escape")
    focus(0)
    first.press("Space")
    focus(17)
    action("map:unfocus").click()
    focus(0)
    evt.dblclick()
    assert p.locator("#detail[open] #evt109.highlight").count() == 1
    action("dismiss").click()
    focus(17)
    p.locator(".mapTrack").click(position={"x": 10, "y": 10})
    focus(0)
    first.dblclick()
    assert p.locator(".threadLane").count() == 2
    paint(17, "rgb(82, 118, 212)")
    evt.click()
    assert evt.evaluate("""c=>getComputedStyle(c.parentElement,'::before').backgroundImage.includes('gradient')""")
    assert not p.locator("#detail").is_visible()
    evt.dblclick()
    assert p.locator("#detail[open] #evt109.highlight").count() == 1
    action("dismiss").click()
    action("map:back").click()
    focus(17)
    action("page:folder").click()
    action("recolor:42").click()
    p.locator("#colorWell").fill("#dd842c")
    assert rgb.input_value() == "0xDD842C"
    p.click('#form [type="submit"]')
    assert p.evaluate("calls.find(r=>r.action==='projectColor'&&r.project_id===42).previous") == "0x5276D4"
    assert action("recolor:42").inner_text() == "0xDD842C"
    action("page:line").click()
    paint(17, "rgb(82, 118, 212)")
    paint(42, "rgb(221, 132, 44)")
    first.click()
    focus(17)
    shot("focus")
    action("map:range:year").click()
    p.select_option("#mapYear", "2026")
    focus(17)
    action("map:range:custom").click()
    p.fill("#rangeForm [name=from]", "2026-12-16")
    p.fill("#rangeForm [name=to]", "2026-12-16")
    p.click("#rangeForm [type=submit]")
    assert p.locator(".mapSlot").count() == 2
    assert p.locator("#mapFocus").is_hidden()
    action("map:range:all").click()
    focus(0)
    first.click()
    focus(17)
    action("theme").click()
    paint(42, "rgb(221, 132, 44)")
    focus(17)
    shot("focus-dark")
    p.set_viewport_size({"width": 680, "height": 630})
    p.select_option("#mapSpace", "1.35")
    focus(17)
    other.dblclick()
    assert p.locator(".threadLane").count() == 1
    action("map:back").click()
    focus(42)
    evt.press("Enter")
    assert p.locator("#detail[open] #evt109.highlight").count() == 1
    action("dismiss").click()
    action("page:folder").click()
    action("register").click()
    assert p.evaluate("main.scrollWidth<=main.clientWidth&&form.scrollWidth<=form.clientWidth")
    assert not errors, errors
    browser.close()
    print("PASS: RGB entry, reuse, palette, edit, same-color ID focus, light/dark gradient shadows, clicks, keyboard, refresh and lanes")

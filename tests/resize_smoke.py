"""Check live viewport changes against a fixed two-project timeline in Chromium."""
from datetime import datetime
import base64
import json
from pathlib import Path
import sys
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[1]
NOW = datetime.fromisoformat("2026-12-28T19:00:00+08:00")
OUT = ROOT / "target/map-preview"
data = dict(tasks=[], bindings=[], events=[])
for i, name, color in [(1, "波形分析工具", "0x5276D4"), (2, "设备调试平台", "0x0E9F86")]:
    root = f"D:\\Demo\\{i}"
    state = dict(status="active", next="继续验证", follow_up="", reason="", resume="", unresolved="")
    data["tasks"].append(dict(id=i, project_id=i, project=name, title=["波形回放", "设备联调"][i-1],
                              color=color, root=root, category="开发工具", state=state, rev=1,
                              created=NOW.isoformat(), progress=NOW.isoformat(), changed=NOW.isoformat(), file=None))


MESSAGES = [
    "建立回放基线，导入 8 通道的采样文件。",
    "连接测试设备，读取固件版本和端口配置。",
    "完成波形预览，增加逐帧定位和通道切换。",
    "更新串口协议，补充断线重连测试。",
    "修复缩放后标记偏移，保留光标所在采样点。",
    "加入设备状态栏，标记最后一次响应时间。",
    "将整段读取改为按需加载。拖动时间轴时，优先读取光标附近的采样数据，后台预取相邻区间，避免大文件首次载入时阻塞界面。",
    "增加数据帧校验并记录丢包位置。",
    "复测 30 分钟连续采样文件，回放正常。",
    "补齐低速设备的响应超时测试。",
    "完成双游标区间测量，显示采样点数和时间差。",
    "修复切换设备后残留的旧波形。",
    "增加标记列表，双击定位对应波形。",
    "校对采集时钟与主机时钟的偏差。",
    "导出选中区间，保留通道名和采样时间。",
    "完成多设备同时接入验证。",
    "复查起止位置，修复末帧漏读。",
    "整理联调日志和兼容设备清单。",
    "回放和导出测试全部通过。",
]


def samples(count, lanes=1):
    for k in ("events", "bindings"):
        data[k].clear()
    for n in range(count):
        i = 1 + n % 2
        lane = (n // 2) % lanes
        key = f"00000000-0000-4000-8000-{10*i+lane:012d}"
        at = NOW.replace(hour=9+n//60, minute=n%60).isoformat()
        if n < lanes*2:
            data["bindings"].append(dict(task=i, thread=key, granted=at, revoked=None,
                                         thread_title=["采集与回放", "自动化验证", "问题复查"][lane]))
        data["events"].append(dict(id=1+n, task=i, thread=key, at=at, kind="progress",
                                   summary=MESSAGES[n % len(MESSAGES)], detail={}))


samples(19)
with sync_playwright() as pw:
    browser = pw.chromium.launch(ignore_default_args=["--hide-scrollbars"])
    p = browser.new_page(locale="zh-CN", timezone_id="Asia/Shanghai")
    p.clock.set_fixed_time(NOW)
    cdp = p.context.new_cdp_session(p)
    p.set_default_timeout(4000)
    errors = []
    p.on("pageerror", lambda e: errors.append(str(e)))
    p.route("http://timeline.localhost/**", lambda r: r.fulfill(path=ROOT/"ui"/(r.request.url.split("/")[-1] or "index.html")))
    p.add_init_script("""window.zoomRequests=[];window.ipc={postMessage(raw){
        const r=JSON.parse(raw);
        if(r.action==='zoom')zoomRequests.push(r.percent);
        const data=r.action==='load'?structuredClone(fixture):r.action==='info'?{zoom:80}:r.action==='zoom'?{zoom:r.percent}:null;
        window.reply(r.seq,{data});
    }};window.fixture="""+json.dumps(data))
    p.goto("http://timeline.localhost/")

    def action(key):
        return p.locator(f'[data-a="{key}"]').first

    def size(width, height, dpi=1, zoom=.8):
        # Match the CSS viewport and backing pixels supplied to WebView2.
        scale = dpi * zoom
        cdp.send("Emulation.setDeviceMetricsOverride", dict(
            width=round(width/scale), height=round(height/scale), deviceScaleFactor=scale, mobile=False))
        p.evaluate("()=>new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(()=>done())))")

    def measure():
        return p.locator(".mapViewport").first.evaluate("""v=>{
            const view=v.getBoundingClientRect(),cards=[...v.querySelectorAll('.mapCard')];
            const boxes=cards.map(c=>c.getBoundingClientRect()),panel=v.closest('.mapPanel');
            const center=view.x+v.clientWidth/2;
            const branches=[...v.querySelectorAll('.mapBranch')].map(b=>b.getBoundingClientRect());
            const intersects=(a,b)=>a.left<b.right&&a.right>b.left&&a.top<b.bottom&&a.bottom>b.top;
            const css=getComputedStyle(main),content=main.clientWidth-parseFloat(css.paddingLeft)-parseFloat(css.paddingRight);
            const slots=[...v.querySelectorAll('.mapDot')].map(dot=>dot.getBoundingClientRect().x);
            return {width:v.clientWidth,height:v.clientHeight,free:content-panel.offsetWidth,
                bottom:innerHeight-panel.getBoundingClientRect().bottom,outer:main.scrollWidth>main.clientWidth,
                visible:boxes.filter(b=>b.left>=view.left-.5&&b.right<=view.right+.5).length,
                card:boxes[0].width,font:getComputedStyle(cards[0].querySelector('.mapSummary')).fontSize,
                center:slots.reduce((idx,x,i)=>Math.abs(x-center)<Math.abs(slots[idx]-center)?i:idx,0),
                left:v.scrollLeft,right:v.scrollWidth-v.clientWidth-v.scrollLeft,
                clipped:boxes.some(b=>b.top<view.top-.5||b.bottom>view.top+v.clientHeight+.5),
                overlap:boxes.some((b,i)=>boxes.some((c,j)=>i!==j&&(intersects(b,c)||intersects(b,branches[j]))))};
        }""")

    def valid(g):
        assert abs(g["free"]) <= 1 and not (g["outer"] or g["clipped"] or g["overlap"]), g

    def preview(name):
        if "--preview" in sys.argv:
            OUT.mkdir(exist_ok=True, parents=True)
            p.mouse.move(0, 0)
            shot = cdp.send("Page.captureScreenshot", {"format":"png", "fromSurface":True})
            (OUT/(name+".png")).write_bytes(base64.b64decode(shot["data"]))

    action("page:line").click()
    action("map:range:7").click()
    size(1366, 768)
    small = measure()
    action("map:project:1").click()
    size(2512, 1417)
    wide = measure()
    print(f"80% zoom, 1366x768 to 2512x1417, full cards {small['visible']} -> {wide['visible']}")
    preview("wide")
    valid(small)
    valid(wide)
    assert 0 <= wide["bottom"] <= 44, wide
    assert wide["visible"] == 21 and wide["visible"] > small["visible"]
    assert wide["card"] == small["card"] and wide["font"] == small["font"]
    assert p.locator(".mapSlot.focused").count() == 11
    assert action("map:range:7").get_attribute("aria-pressed") == "true"

    def scroll(ratio):
        p.locator(".mapViewport").first.evaluate("(v,k)=>v.scrollLeft=k*(v.scrollWidth-v.clientWidth)", ratio)
        p.evaluate("()=>new Promise(done=>requestAnimationFrame(()=>done()))")

    # The reviewed end must survive a round trip through a screen where everything fits.
    size(1366, 768)
    scroll(1)
    assert measure()["right"] <= 1
    size(2512, 1417)
    assert measure()["right"] == 0
    p.evaluate("refresh(true)")
    size(1366, 768)
    assert measure()["right"] <= 1, measure()
    samples(120)
    p.evaluate("async data=>{window.fixture=data;await refresh(true)}",data)
    scroll(.45)
    anchor=measure()["center"]
    for w,h,dpi in [(1920,1080,1), (2512,1417,1), (2560,1440,1.25), (3840,2160,1.5), (3840,2160,1), (1366,768,1)]:
        size(w,h,dpi)
        g=measure()
        valid(g)
        assert abs(g["center"]-anchor) <= 1, (w,h,dpi,anchor,g)
        assert g["card"] == small["card"] and g["font"] == small["font"]
        assert p.locator(".mapSlot.focused").count() == 61
    assert p.evaluate("zoomRequests.length===0 && info.zoom===80")
    # Check short windows, tall displays and the boundaries of the staggered layout.
    for w,h in [(850,560), (1330,1000), (1550,1030), (1920,1145), (2000,1150), (2400,1285)]:
        size(w,h)
        valid(measure())
    for scale in ("1.8", "1.35", "1"):
        p.select_option("#mapSpace", scale)
        size(2512,1417)
        valid(measure())
        size(1366,768)
        valid(measure())

    # With several conversations, expanded lanes share free space and folded
    # ones keep only their heading. No additional zoom requests should occur.
    samples(60,3)
    p.evaluate("async data=>{window.fixture=data;await refresh(true)}",data)
    action("map:range:all").click()
    action("map:project:1").dblclick()
    size(2512,1417)
    assert p.locator(".threadLane").count()==3
    lanes=measure()
    valid(lanes)
    assert p.evaluate("main.scrollHeight<=main.clientHeight+1")
    p.locator('.threadBar [aria-expanded="true"]').last.click()
    assert p.locator('.threadBar [aria-expanded="false"]').count()==1
    folded=measure()
    valid(folded)
    assert folded["height"]>lanes["height"], (lanes, folded)
    size(1366,768)
    valid(measure())
    assert p.evaluate("main.scrollHeight>main.clientHeight")
    assert p.locator(".eventMap").count()==2
    action("map:back").click()
    size(2512,1417)
    action("map:grid").click()
    p.select_option("#period","30")
    assert p.evaluate("grid.clientWidth>2500 && grid.scrollWidth<=grid.clientWidth+1")
    for tab in ("home","folder","wait","settings"):
        action("page:"+tab).click()
        assert p.evaluate("main.scrollWidth<=main.clientWidth")
        if tab in ("home", "folder"):
            assert p.locator(".table").first.bounding_box()["width"]>2500
    assert p.evaluate("zoomRequests.length===0 && info.zoom===80")
    action("page:line").click()
    action("map:diagram").click()
    p.keyboard.press("Control+=")
    p.wait_for_function("info.zoom===90")
    size(2512,1417,zoom=.9)
    valid(measure())
    size(1920,1080,1.25,.9)
    valid(measure())
    assert p.evaluate("zoomRequests.join(',')==='90' && info.zoom===90")
    for percent in (70, 100, 160):
        key="Control+0" if percent==100 else "Control+-" if percent==70 else "Control+="
        for _ in range({70:2,100:1,160:6}[percent]):
            p.keyboard.press(key)
        p.wait_for_function("n=>info.zoom===n",arg=percent)
        n=p.evaluate("zoomRequests.length")
        for w,h in [(850,560),(1920,1080),(3840,2160)]:
            size(w,h,zoom=percent/100)
            valid(measure())
            assert p.evaluate("zoomRequests.length")==n
    assert not errors, errors
    print("PASS: viewport, DPI, manual zoom, centre/end position, lanes, folding, grid and other views")
    browser.close()

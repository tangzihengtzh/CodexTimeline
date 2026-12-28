"""Exercise the packaged CLI and a dense timeline in an isolated, disposable profile."""
from datetime import date, datetime, time, timedelta
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[1]
CLI = ROOT / "target" / "release" / "progress.exe"


def snapshot(home):
    def progress(i, *args, rows=None):
        env = dict(os.environ, TIMELINE_HOME=str(home), CODEX_THREAD_ID=f"00000000-0000-4000-8000-{i:012d}")
        payload = json.dumps(rows, ensure_ascii=False).encode() if rows is not None else None
        return json.loads(subprocess.check_output([CLI, *args], input=payload, env=env))

    def record(delta, title):
        when = datetime.combine(date.today() - timedelta(days=delta), time(12)).astimezone()
        return dict(at=when.isoformat(), summary=title or when.strftime("%Y.%m.%d · 模拟测试记录"))

    for i, name in enumerate(("时间线测试", "开发工具"), 1):
        root = home / name
        root.mkdir()
        progress(i, "register", "--root", root, "--project", name, "--task", "密集记录验证",
                 "--category", name, "--color", "0x227CCC", "--consent")
        rows = [record(d, "") for d in (88, 57, 27, 18, 13, 8)] if i == 1 else []
        rows.extend(record(1, f"同秒记录 {j+1}") for j in range(100))
        result = progress(i, "backfill", str(i), "--confirmed", "--json", "-", rows=rows)
        assert result["added"] == len(rows)
    path = Path(progress(1, "export")["export"])
    assert path.is_relative_to(home)
    return json.loads(path.read_text(encoding="utf-8"))


with tempfile.TemporaryDirectory() as temp:
    data = snapshot(Path(temp))

with sync_playwright() as pw:
    browser = pw.chromium.launch(ignore_default_args=["--hide-scrollbars"])
    p = browser.new_page(viewport={"width": 1610, "height": 870}, locale="zh-CN")
    p.set_default_timeout(3500)
    errors = []
    p.on("pageerror", lambda e: errors.append(str(e)))
    p.route("http://timeline.localhost/**", lambda r: r.fulfill(path=ROOT / "ui" / (r.request.url.split("/")[-1] or "index.html")))
    p.add_init_script("""window.ipc={postMessage(raw){
        const r=JSON.parse(raw),data=r.action==='load'?structuredClone(fixture):r.action==='info'?{zoom:100}:null;
        window.reply(r.seq,{data});
    }};window.fixture=""" + json.dumps(data))
    p.goto("http://timeline.localhost/")

    def click(key):
        p.locator(f'[data-a="{key}"]').first.click()

    def geometry():
        return p.locator(".mapViewport").evaluate("""v=>{
            const rect=v.getBoundingClientRect();
            const cards=[...v.querySelectorAll('.mapCard')].map(c=>c.getBoundingClientRect());
            return {width:v.scrollWidth,visible:v.clientWidth,left:v.scrollLeft,bar:v.offsetHeight-v.clientHeight,
                clipped:cards.some(c=>c.top<rect.top||c.bottom>rect.top+v.clientHeight),
                overlap:cards.some((c,i)=>i>1&&c.left<cards[i-2].right),
                outer:main.scrollWidth>main.clientWidth};
        }""")

    def check():
        g = geometry()
        assert g["width"] > 10*g["visible"] and g["bar"] >= 12, g
        assert not any(g[k] for k in ["clipped", "overlap", "outer"]), g
        return g

    click("page:line")
    click("map:range:90")
    cards = p.locator(".projectMap .eventCard")
    assert sum(e["kind"] == "join" for e in data["events"]) == 2
    expected = sorted((e for e in data["events"] if e["kind"] != "join"), key=lambda e: (e["at"], e["id"]))
    assert cards.count() == len(expected) == 206
    assert cards.evaluate_all("cs=>cs.map(c=>+c.dataset.a.split(':')[2])") == [e["id"] for e in expected]
    assert p.locator(".projectCard").count() == 2
    g = check()
    assert g["left"] == 0
    if "--preview" in sys.argv:
        p.mouse.move(0, 0)
        p.screenshot(path=ROOT / "target" / "map-preview" / "density.png")
    # Drag the actual horizontal scrollbar, then the chart. Neither should open a card.
    v = p.locator(".projectMap")
    b = v.bounding_box()
    cards.first.click()
    assert p.locator(".focused .eventCard").count() == 106
    assert p.locator(".subdued .eventCard").count() == 100
    assert not p.locator("#detail[open]").count()
    p.mouse.move(b["x"]+20, b["y"]+b["height"]-g["bar"]/2)
    p.mouse.down()
    p.mouse.move(b["x"]+b["width"]-5, b["y"]+b["height"]-g["bar"]/2, steps=10)
    p.mouse.up()
    p.wait_for_function("()=>{const v=document.querySelector('.projectMap');return v.scrollLeft+v.clientWidth>=v.scrollWidth-2}")
    p.evaluate("refresh(true)")
    end = check()
    assert end["left"] + end["visible"] >= end["width"] - 2, end
    # Start dragging from a card in the other project. The focus should stay put.
    box = p.locator(".subdued .eventCard").last.bounding_box()
    x, y = box["x"]+10, box["y"]+35
    p.mouse.move(x, y)
    p.mouse.down()
    p.mouse.move(x+250, y, steps=5)
    p.mouse.up()
    assert abs(geometry()["left"] - end["left"] + 250) < 2
    assert p.locator(".focused .eventCard").count() == 106
    assert not p.locator("#detail[open]").count()
    p.mouse.move(0, 0)
    for scale in ("1.35", "1.8"):
        p.select_option("#mapSpace", scale)
        assert check()["width"] > g["width"]
    click("map:range:7")
    assert cards.count() == 200 and check()["left"] == 0
    p.set_viewport_size({"width": 820, "height": 700})
    p.select_option("#mapSpace", "1")
    check()
    p.locator('[data-a="map:project:2"]').dblclick()
    assert p.locator(".eventMap .eventCard").count() == 100
    check()
    click("map:back")
    assert check()["left"] > 0
    p.select_option("#smallFilter", "时间线测试")
    assert cards.count() == 100 and check()["left"] == 0
    assert not errors, errors
    browser.close()
    print(f"PASS: isolated CLI, 206 events in order, 200 same-second records, {g['bar']}px scrollbar, drag, spacing, drill-down, refresh, category reset")

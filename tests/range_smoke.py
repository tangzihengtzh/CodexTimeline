"""Synthetic WebView data, with the local date frozen to make the edge days deterministic."""
from datetime import datetime, timedelta
import json
from pathlib import Path
import sys
from playwright.sync_api import sync_playwright

ROOT=Path(__file__).resolve().parents[1]
NOW=datetime.fromisoformat('2026-12-28T12:00:00+08:00')
SAMPLES=['2026-10-01','2026-11-01','2026-12-01','2026-12-10','2026-12-15','2026-12-20']
data=dict(tasks=[],events=[],bindings=[])
def thread(i):
    return f"00000000-0000-4000-8000-{i:012d}"
def event(i,d,kind='progress',clock='12:00:00',owner=None):
    key=len(data["events"])+1
    data["events"].append(dict(task=i,id=key,thread=thread(owner or i),kind=kind,
        summary=(d.replace('-','.')+' · 模拟测试记录' if kind=='history' else f"记录 {key}"),
        at=d+'T'+clock+'+08:00',detail={}))
def add(i,project,joined,owner=None):
    state=dict(status="active",next="验证",reason="",resume="",unresolved="",follow_up="")
    at=joined+"T16:00:00+08:00"
    data["tasks"].append(dict(id=i,project_id=project,project=['','时间线测试','其他项目'][project],
        root="E:\\Example",category="开发工具",state=state,created=at,progress=at,changed=at,file=None,
        commit=None,rev=1,title=f"跨度验证 {i}"))
    data["bindings"].append(dict(task=i,thread=thread(owner or i),granted=at,activity=None,revoked=None))
    event(i,joined,'join','16:00:00',owner)
add(1,1,'2026-12-28')
for d in SAMPLES:
    event(1,d,'history','00:00:00' if d==SAMPLES[0] else '23:59:59.999' if d==SAMPLES[-1] else '12:00:00')
add(2,2,'2026-12-27')
add(3,1,'2026-12-28',1)
add(4,1,'2026-12-26')
event(1,'2025-12-31')
event(1,'2026-01-01')
for delta in (6,7,29,30,89,90):
    event(2,(NOW-timedelta(days=delta)).date().isoformat(),clock='00:00:00')
event(1,'2026-12-28','progress','23:59:59.999')
event(1,'2026-12-05',owner=99)
event(1,'2026-12-05')
data['events'][-1]['thread']=None
data['events'].sort(key=lambda e:e['at'],reverse=True)

with sync_playwright() as pw:
    browser=pw.chromium.launch(ignore_default_args=["--hide-scrollbars"])
    p=browser.new_page(viewport={"width":1450,"height":820},locale="zh-CN",timezone_id="Asia/Shanghai")
    p.clock.set_fixed_time(NOW)
    p.set_default_timeout(3000)
    errors=[]
    p.on("pageerror",lambda e:errors.append(str(e)))
    p.route("http://timeline.localhost/**",lambda r:r.fulfill(path=ROOT/"ui"/(r.request.url.split("/")[-1] or "index.html")))
    p.add_init_script("""window.ipc={postMessage(raw){
        const r=JSON.parse(raw);window.last=r;
        const data=r.action==='load'?structuredClone(fixture):r.action==='info'?{version:'0.4.0',zoom:100}:null;
        window.reply(r.seq,{data});
    }};window.fixture="""+json.dumps(data))
    p.goto("http://timeline.localhost/")
    def click(key):
        p.locator(f'[data-a="{key}"]').first.click()
    def start_custom(a,b):
        click("map:range:custom")
        p.fill("#rangeForm [name=from]",a)
        p.fill("#rangeForm [name=to]",b)
    def apply():
        p.click('#rangeForm [type=submit]')
    def dates():
        return p.locator(".threadLane time").evaluate_all("els=>els.map(e=>e.dateTime.slice(0,10)).sort()")
    def overview_ids():
        return p.locator(".projectMap .eventCard").evaluate_all(
            "cards=>cards.map(card=>Number(card.dataset.a.split(':')[2]))")
    def expect_overview(start,end):
        registered={(b['task'],b['thread']) for b in data['bindings']}
        expected=sorted((e for e in data['events'] if e['kind']!='join' and (e['task'],e['thread']) in registered
                         and start<=e['at'][:10]<=end),key=lambda e:(e['at'],e['id']))
        ids=overview_ids()
        assert ids==[e['id'] for e in expected],(start,end,'rendered',ids,'expected',len(expected))
        assert f"{len(ids)} 条记录" in p.locator('.mapCounts').inner_text()
        assert p.locator('.projectMap time').count()==len(ids)
        assert p.locator('.projectMap .projectCard').count()==2
        return ids
    def shot(name):
        if '--preview' in sys.argv:
            out=ROOT/'target'/'map-preview'
            out.mkdir(exist_ok=True,parents=True)
            p.mouse.move(0,0)
            p.screenshot(path=out/(name+'.png'))
    def layout():
        assert p.evaluate("""main.scrollWidth<=main.clientWidth && [...document.querySelectorAll('.rangeOptions button')].every(
            b=>b.getBoundingClientRect().left>=0 && b.getBoundingClientRect().right<=innerWidth)"""),p.viewport_size
    click('page:line')
    assert p.locator('.rangeOptions button').count()==6
    assert p.locator('.projectCard').count()==2
    all_ids=expect_overview("0001-01-01","9999-12-31")
    assert not p.locator('#stale, #filter, .mapControls, [data-a="map:first"], [data-a="map:recent"]').count()
    for length in [7,30,90]:
        click('map:range:'+str(length))
        start=(NOW-timedelta(days=length-1)).date().isoformat()
        end=NOW.date().isoformat()
        preset=expect_overview(start,end)
        assert '3 项任务' in p.locator('[data-a="map:project:1"]').inner_text()
        assert p.locator('.projectMap .history').count()=={7:0,30:4,90:6}[length]
        start_custom(start,end);apply()
        assert expect_overview(start,end)==preset
        click('map:range:'+str(length))
        p.locator('[data-a="map:project:2"]').dblclick()
        expected=sorted(e['at'][:10] for e in data["events"] if e['kind']!='join' and e['task']==2 and e['at'][:10]>=(NOW-timedelta(days=length-1)).date().isoformat())
        assert dates()==expected,(length,dates(),expected)
        click("map:back")
    click('map:range:year')
    assert p.locator('#mapYear').input_value()=='2026'
    annual=expect_overview("2026-01-01","2026-12-31")
    assert p.locator('.projectMap .history').count()==6 and len(annual)==len(all_ids)-1
    start_custom('2026-01-01','2026-12-31');apply()
    assert overview_ids()==annual
    click('map:range:year')
    p.locator('[data-a="map:project:1"]').dblclick()
    assert '2026-01-01' in dates() and '2025-12-31' not in dates()
    p.select_option('#mapYear','2025')
    assert dates()==['2025-12-31']
    click('map:back')
    assert p.locator('.projectCard').count()==1
    click('map:range:all')
    # The second project should bracket the sample interval without a record inside it.
    p.evaluate("""async()=>{fixture.events=fixture.events.filter(e=>e.task!==2||e.at.slice(0,10)<'2026-10-01'||e.at.slice(0,10)>'2026-12-20');await refresh(true)}""")
    start_custom(SAMPLES[-1],SAMPLES[0]);apply()
    assert p.locator('#validation').inner_text()
    p.keyboard.press('Escape')
    assert p.locator('.rangeOptions .on').inner_text()=='全部'
    start_custom(SAMPLES[0],SAMPLES[-1]);apply()
    assert p.locator('.projectCard').count()==1
    assert p.locator('.eventCard').count()==6
    assert p.locator('.projectMap time').evaluate_all("els=>els.map(e=>e.dateTime.slice(0,10))")==SAMPLES
    assert "6 条记录" in p.locator(".mapCounts").inner_text()
    assert "1 项任务" in p.locator('.projectCard').inner_text()
    assert p.locator('.mapBottom').inner_text().strip()=="2026.10.01 — 2026.12.20"
    layout();shot("selected-range")
    p.locator('[data-a="map:project:1"]').dblclick()
    assert p.locator('.threadLane').count()==1
    assert dates()==SAMPLES
    assert p.locator('.mapGap').all_inner_texts()==['+31 天','+30 天','+9 天','+5 天','+5 天']
    shot('selected-lane')
    p.locator('[data-a="detail:1:2"]').dblclick()
    assert p.locator('#evt2.highlight').count()==1
    click('dismiss')
    p.evaluate("refresh(true)")
    assert dates()==SAMPLES
    start_custom('2026-12-05','2026-12-05');apply()
    assert p.locator('.empty').count()==1 and p.locator('.mapTrail').count()==1
    start_custom('2026-12-20','2026-12-20');apply()
    assert dates()==['2026-12-20']
    click('map:range:all');assert p.locator('.threadLane').count()==2
    click('map:back')
    click('map:range:90')
    assert p.locator('.projectMap time').first.get_attribute("datetime").startswith("2026-09-30")
    click('map:grid');assert not p.locator('.rangePicker').count()
    assert p.locator('#period').input_value()=='14'
    click('map:diagram')
    assert '90' in p.locator('.rangeOptions .on').inner_text()
    start_custom(SAMPLES[0],SAMPLES[-1]);apply()
    click('theme')
    for width in (1050,833,716,680,585,531):
        p.set_viewport_size({"width":width,"height":450})
        layout()
    shot('compact-range')
    start_custom(SAMPLES[0],SAMPLES[-1]);apply()
    click('map:range:all');layout()
    # Only registration dates are available. Keep title cards without inventing events.
    p.set_viewport_size({"width":1450,"height":820})
    p.evaluate("""async dates=>{
        const task=fixture.tasks[0],link=fixture.bindings[0];
        fixture.tasks=[];fixture.bindings=[];fixture.events=[];
        dates.forEach((date,index)=>{
            const id=index+1,at=date+'T23:59:59.999+08:00';
            const thread=link.thread.slice(0,-2)+String(id).padStart(2,'0');
            fixture.tasks.push({...task,id,project_id:id,project:'新项目 '+id,created:at,progress:null});
            fixture.bindings.push({...link,task:id,thread,granted:at});
            fixture.events.push({id,task:id,thread,at,kind:'join',summary:'登记',detail:{}});
        });
        await refresh(true);
    }""",[(NOW-timedelta(days=d)).date().isoformat() for d in (0,6,7,29,30,89,90)]+["2024-01-01"])
    def registrations(expected):
        ids=p.locator('.projectCard').evaluate_all("cs=>cs.map(c=>+c.dataset.a.split(':')[2]).sort()")
        assert ids==expected,(ids,expected)
        assert '0 条记录' in p.locator('.mapCounts').inner_text()
        assert not p.locator('.eventCard,.mapSlot time').count()
    registrations(list(range(1,9)))
    # Start a fresh map to test the default custom range without cached dates.
    only_registrations=p.evaluate("fixture")
    p.reload()
    p.evaluate("async data=>{window.fixture=data;await refresh(true)}",only_registrations)
    click('page:line')
    click('map:range:custom')
    assert p.locator('#rangeForm [name=from]').input_value()=='2024-01-01'
    p.keyboard.press('Escape')
    for length,n in [(7,2),(30,4),(90,6)]:
        click('map:range:'+str(length))
        registrations(list(range(1,n+1)))
        start_custom((NOW-timedelta(days=length-1)).date().isoformat(),NOW.date().isoformat())
        apply()
        registrations(list(range(1,n+1)))
    click('map:range:year')
    registrations(list(range(1,8)))
    p.select_option('#mapYear','2024')
    registrations([8])
    click('map:range:7')
    p.locator('[data-a="map:project:1"]').dblclick()
    p.evaluate("refresh(true)")
    assert p.locator(".threadLane .empty").count()==1
    click('map:back')
    start_custom('2026-12-28','2026-12-28');apply()
    registrations([1])
    assert not errors,errors
    browser.close()
    print('PASS: registration-only cards, date presets, calendar year, inclusive backfills, overview, shared threads, empty state, refresh, custom dates, grid isolation, narrow layout')

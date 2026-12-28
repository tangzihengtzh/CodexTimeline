"""Exercise the installed signature.py check command. Only Git output and the index are fixtures.
No Git repository, reservation, user index change or real commit is needed.
"""
import hashlib
import json
import os
import shutil
import subprocess
import tempfile
from pathlib import Path

root=Path(__file__).resolve().parents[1]
cli=root/"target/release/progress.exe"
tool=Path(os.environ.get("CODEX_HOME",str(Path.home()/".codex")))/"skills/git-changelog-signature/scripts/signature.py"
a="00000000-0000-4000-8000-000000000001"
b="00000000-0000-4000-8000-000000000002"
oid="a"*40
tag="Submit_20000101_0000"
fixture=r'''
fn main(){
    let args=std::env::args().skip(1).collect::<Vec<_>>().join(" ");
    let id="a".repeat(40);
    let tag="Submit_20000101_0000";
    if args=="rev-parse --show-toplevel"{println!(".");}
    else if args.starts_with("rev-parse --verify")||args.starts_with("log --all"){println!("{id}");}
    else if args.starts_with("show -s --format=%B"){println!("fixture\n\n{tag}");}
    else if args.starts_with("show -s --format=%ct%n%s"){println!("946656000\nfixture");}
    else if args.starts_with("show --format= --first-parent"){
        if std::env::var("NO_MATCH").is_err(){println!("+### {tag}");}
    }else{std::process::exit(3);}
}'''
with tempfile.TemporaryDirectory() as d:
    temp=Path(d)
    source=temp/"fixture.rs"
    source.write_text(fixture,encoding="utf-8")
    subprocess.run(["rustc",str(source),"-o",str(temp/"git.exe")],cwd=temp,check=True)
    copy=temp/"codex/skills/git-changelog-signature/scripts/signature.py"
    copy.parent.mkdir(parents=True)
    shutil.copyfile(tool,copy)
    index=temp/"codex/submit-signatures"
    index.mkdir()
    env=dict(os.environ,CODEX_HOME=str(temp/"codex"),TIMELINE_HOME=str(temp/"db"),CODEX_THREAD_ID=a)
    env["PATH"]=d+os.pathsep+env["PATH"]
    def run(*args,ok=True,**extra):
        p=subprocess.run([cli,*args],cwd=temp,capture_output=True,encoding="utf-8",env={**env,**extra})
        assert (p.returncode==0)==ok,(p.stdout,p.stderr)
        if ok:return json.loads(p.stdout)
    run("register","--root",d,"--task","授权测试","--project","测试","--color","0x0055AA","--consent")
    run("link","1","--consent",CODEX_THREAD_ID=b)
    run("attach","1","--confirmed",ok=False)
    (index/(tag+".json")).write_text(json.dumps(dict(thread=hashlib.sha256(a.encode()).hexdigest(),commit=oid)))
    run("attach","1","--confirmed",ok=False,CODEX_THREAD_ID=b)
    run("attach","1","--confirmed",ok=False,NO_MATCH="1")
    run("attach","1",oid,ok=False)
    assert not any(e["signature"] for e in run("show","1")["events"])
    assert run("attach","1","--confirmed",oid)==dict(signature=tag,commit=oid,added=True)
    assert run("attach","1","--confirmed",tag)["added"] is False
    assert len(run("list","--search",tag))==1
    events=[e for e in run("show","1")["events"] if e["signature"]==tag]
    assert len(events)==1 and events[0]["thread"]==a
    print("PASS: installed signature.py + isolated Git output/index. unknown, other-thread, missing CHANGELOG, verified attach, deduplication, search.")

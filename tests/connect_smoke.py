"""Check rule upgrades in an isolated Codex profile with no real user data."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
BEGIN = "<!-- CODEX_TIMELINE_BEGIN -->"
END = "<!-- CODEX_TIMELINE_END -->"

with tempfile.TemporaryDirectory() as tmp:
    home = Path(tmp) / "用户"
    home.mkdir()
    package = Path(tmp) / "package"
    package.mkdir()
    shutil.copytree(ROOT / "integration", package / "integration")
    shutil.copyfile(ROOT / "connect.ps1", package / "connect.ps1")
    (package / "progress.exe").touch()
    env = dict(os.environ, CODEX_HOME=str(home), TIMELINE_HOME=str(Path(tmp) / "timeline"))
    shell = shutil.which("pwsh") or "powershell.exe"

    def run(*flags, ok=True):
        process = subprocess.run([shell, "-NoProfile", "-NonInteractive", "-File",
                                  str(package / "connect.ps1"), *flags],
                                 cwd=package, env=env, capture_output=True)
        assert (process.returncode == 0) == ok, (process.stdout, process.stderr)

    agents = home / "AGENTS.md"
    hook = home / "hooks.json"
    hook.write_bytes(b'{"hooks":{}}')
    skill = home / "skills/progress-tracker/SKILL.md"
    run()
    assert not agents.exists() and not skill.exists()
    run("-Connect")
    assert agents.read_text(encoding="utf-8").count(BEGIN) == 1
    assert "--confirmed" in skill.read_text(encoding="utf-8")
    assert str(package / "progress.exe") in skill.read_text(encoding="utf-8")

    prefix = b"\xef\xbb\xbf" + "# 用户规则\n\n".encode()
    suffix = "\n\n尾部规则\n".encode()
    old = prefix + f"{BEGIN}\nold\n{END}".encode() + suffix
    agents.write_bytes(old)
    run("-Connect")
    expected = (ROOT / "integration/global.md").read_text(encoding="utf-8").strip().encode()
    assert agents.read_bytes() == prefix + expected + suffix
    run("-Connect")
    assert [p.read_bytes() for p in home.glob("AGENTS.md.*.bak")] == [old]

    before = skill.read_bytes()
    for bad in [BEGIN, END, END + BEGIN, BEGIN + END + BEGIN + END]:
        agents.write_bytes(bad.encode())
        run("-Connect", ok=False)
        assert agents.read_bytes() == bad.encode() and skill.read_bytes() == before
    assert hook.read_bytes() == b'{"hooks":{}}'
    print("PASS: sample, install, managed block upgrade, UTF-8 BOM, backup, repeat install, malformed markers, hooks")

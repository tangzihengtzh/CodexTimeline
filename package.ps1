$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { throw 'Build failed.' }
    $out = Join-Path $PSScriptRoot 'dist'
    New-Item -Path "$out\integration\progress-tracker\agents" -ItemType Directory -Force | Out-Null
    Copy-Item -LiteralPath 'target\release\progress.exe','target\release\CodexTimeline.exe','AGENTS.md','CHANGELOG.md','README.md','README.en.md','LICENSE','数据与接入.md','connect.ps1' -Destination $out -Force
    New-Item -Path "$out\docs\images" -ItemType Directory -Force | Out-Null
    Copy-Item -LiteralPath 'docs\images\timeline.png' -Destination "$out\docs\images" -Force
    Copy-Item -LiteralPath 'integration\global.md' -Destination "$out\integration" -Force
    Copy-Item -LiteralPath 'integration\progress-tracker\SKILL.md' -Destination "$out\integration\progress-tracker" -Force
    Copy-Item -LiteralPath 'integration\progress-tracker\agents\openai.yaml' -Destination "$out\integration\progress-tracker\agents" -Force
    & "$out\connect.ps1"
    Write-Output "Built $out"
} finally { Pop-Location }

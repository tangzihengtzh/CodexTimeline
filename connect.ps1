# Run from the packaged folder. Without -Connect generate only a sample, never enable hooks.
param([switch]$Connect)
$ErrorActionPreference = 'Stop'
$utf8 = [System.Text.UTF8Encoding]::new($false)
$exe = (Get-Item -LiteralPath (Join-Path $PSScriptRoot 'progress.exe')).FullName
$action = @{hooks=@(@{type='command';command=('"'+$exe+'" hook');timeout=3})}
$sample = @{hooks=@{Stop=@($action);Interrupt=@($action)}} | ConvertTo-Json -Depth 8
[System.IO.File]::WriteAllText((Join-Path $PSScriptRoot 'hooks.example.json'),$sample,$utf8)
if (-not $Connect) { return }
$base = if ($env:CODEX_HOME) { $env:CODEX_HOME } else { Join-Path $HOME '.codex' }
$global = Join-Path $base 'AGENTS.md'
if (Test-Path -LiteralPath (Join-Path $base 'AGENTS.override.md')) { throw 'AGENTS.override.md detected. Review global scope first.' }
$target = Join-Path $base 'skills\progress-tracker'
$source = Join-Path $PSScriptRoot 'integration\progress-tracker'
$marker = '<!-- Installed by Codex Timeline -->'
$skill = Join-Path $target 'SKILL.md'
if ((Test-Path -LiteralPath $target) -and (!(Test-Path -LiteralPath $skill) -or !([System.IO.File]::ReadAllText($skill).Contains($marker)))) {
    throw 'A different progress-tracker skill is already present.'
}
$template = [System.IO.File]::ReadAllText((Join-Path $source 'SKILL.md'))
$body = $template.Replace('__TIMELINE_CLI__',$exe.Replace("'","''"))
$rules = [System.IO.File]::ReadAllText((Join-Path $PSScriptRoot 'integration\global.md')).Trim()
$old = if (Test-Path -LiteralPath $global) {[System.IO.File]::ReadAllText($global)} else {''}
if ($old.Contains('<!-- CODEX_TIMELINE_BEGIN -->') -and !$old.Contains('<!-- CODEX_TIMELINE_END -->')) {
    throw 'Incomplete global rules block. Check AGENTS.md.'
}
New-Item -ItemType Directory -Path (Join-Path $target 'agents') -Force | Out-Null
[System.IO.File]::WriteAllText($skill,"$body`n$marker`n",$utf8)
Copy-Item -LiteralPath (Join-Path $source 'agents\openai.yaml') -Destination (Join-Path $target 'agents') -Force
if (!$old.Contains('<!-- CODEX_TIMELINE_BEGIN -->')) {
    [System.IO.File]::AppendAllText($global,"`r`n`r`n$rules`r`n",$utf8)
}
Write-Output "Connected $skill and $global. Hooks are unchanged."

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
$begin = '<!-- CODEX_TIMELINE_BEGIN -->'
$end = '<!-- CODEX_TIMELINE_END -->'
$encoding = $utf8
$old = ''
$exists = Test-Path -LiteralPath $global
if ($exists) {
    $reader = [System.IO.StreamReader]::new($global,$utf8,$true)
    try {
        $old = $reader.ReadToEnd()
        $encoding = $reader.CurrentEncoding
    } finally { $reader.Dispose() }
}
$first = $old.IndexOf($begin,[StringComparison]::Ordinal)
$last = $old.IndexOf($end,[StringComparison]::Ordinal)
if ($first -ne $old.LastIndexOf($begin,[StringComparison]::Ordinal) -or
    $last -ne $old.LastIndexOf($end,[StringComparison]::Ordinal) -or
    (($first -ge 0 -or $last -ge 0) -and ($first -lt 0 -or $last -lt $first))) {
    throw 'Incomplete or duplicate global rules block. Check AGENTS.md.'
}
$newline = if ($old.Contains("`n") -and !$old.Contains("`r`n")) {"`n"} else {"`r`n"}
$rules = $rules.Replace("`r`n","`n").Replace("`n",$newline)
$updated = if ($first -ge 0) {
    $old.Substring(0,$first) + $rules + $old.Substring($last+$end.Length)
} else {
    $old + $newline + $newline + $rules + $newline
}
New-Item -ItemType Directory -Path (Join-Path $target 'agents') -Force | Out-Null
if (!$old.Equals($updated)) {
    if ($exists) {
        $tmp = "$global.$([guid]::NewGuid()).tmp"
        $backup = "$global.timeline-$(Get-Date -Format yyyyMMdd-HHmmss-fff).bak"
        try {
            [System.IO.File]::WriteAllText($tmp,$updated,$encoding)
            if (!$old.Equals([System.IO.File]::ReadAllText($global))) { throw 'AGENTS.md changed. Retry.' }
            [System.IO.File]::Replace($tmp,$global,$backup)
        } finally {
            if (Test-Path -LiteralPath $tmp) { Remove-Item -LiteralPath $tmp }
        }
        Write-Output "Previous rules saved to $backup"
    } else {
        [System.IO.File]::WriteAllText($global,$rules+$newline,$utf8)
    }
}
[System.IO.File]::WriteAllText($skill,"$body`n$marker`n",$utf8)
Copy-Item -LiteralPath (Join-Path $source 'agents\openai.yaml') -Destination (Join-Path $target 'agents') -Force
Write-Output "Connected $skill and $global. Hooks are unchanged."

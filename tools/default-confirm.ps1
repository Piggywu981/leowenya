# Confirm the *default* run.ps1 tune (LATE_WAIT=0) in a real world-segment run.
# Mirrors run.ps1 defaults exactly (no switches) + scripted keys; fixed window;
# logs to ab-default.log for settle-reparse. Read-only: no source edits, no cargo.
param([int]$Seconds = 420, [string]$Tag = 'default')
$ErrorActionPreference = 'Continue'
$root = 'G:\Leonida\_port'
$Game = 'G:\Leonida\GTA6.Xbox.v1.0.2.1-CYBERLEEK\game_scarlett_master.exe'
$exe  = Join-Path $root 'target\release\victory.exe'
$log  = Join-Path $root "ab-$Tag.log"

# ---- run.ps1 defaults, verbatim ----
$env:VICTORY_GAME_DIR = Split-Path -Parent $Game
$env:VICTORY_CACHE_DIR = "$env:LOCALAPPDATA\ztrx\cache"
$env:VICTORY_DATA_DIR  = "$env:LOCALAPPDATA\ztrx\data"
$env:VICTORY_AMBIENT   = '0.6'
$env:VICTORY_LEVELS_ON_DEMAND = '1'
$env:VICTORY_RELAY            = '2'
$env:VICTORY_LATE_WAIT        = '0'   # <-- the new default under test
$env:VICTORY_WIDE_BACK        = '1'
$env:VICTORY_CARD_REHASH_RUNS = '1'
$env:VICTORY_JOIN_COPIES      = '1'
$env:VICTORY_WIDE_REFRESH     = '1'
$env:VICTORY_TEXTURE_NO_WAIT  = '1'
$env:VICTORY_CARD_FETCH_INFLIGHT = '1'
# mip-skip default (run.ps1 leaves it unset => code default = on for small cards)
Remove-Item 'Env:VICTORY_TEXTURE_MIP_SKIP' -ErrorAction SilentlyContinue
Remove-Item 'Env:VICTORY_TEXTURE_MIP_SKIP_MIN' -ErrorAction SilentlyContinue
Remove-Item 'Env:VICTORY_INDIRECT_WINDOW' -ErrorAction SilentlyContinue
Remove-Item 'Env:VICTORY_INDIRECT_GATHER' -ErrorAction SilentlyContinue
Remove-Item 'Env:VICTORY_HEAP_WORKER' -ErrorAction SilentlyContinue
# ensure A/B knobs from other tools are not leaking in
foreach ($k in 'VICTORY_TITLE_PATCH','VICTORY_GPU_TIMING','VICTORY_D3D12_DRED',
               'VICTORY_INPLACE','VICTORY_MASKED_PATCH','VICTORY_DISPLAY_MODE',
               'VICTORY_CARD_WINDOWS_MB','VICTORY_WIDE_MERGE','VICTORY_HEAP_WORKER') {
  Remove-Item "Env:$k" -ErrorAction SilentlyContinue
}
# scripted first-run keys (same as run.ps1 -Guide)
$env:VICTORY_KEYS = '10:Down,14:Down,18:Enter,28:Down,32:Down,36:Enter,' +
    '46:Down,50:Down,54:Enter,64:Down,68:Down,72:Enter,84:Down,88:Down,92:Enter,' +
    '104:Down,108:Down,112:Enter'

Write-Host "DEFAULT-CONFIRM tag=$Tag LATE_WAIT=$($env:VICTORY_LATE_WAIT) window=${Seconds}s -> $log"
$proc = Start-Process -FilePath $exe `
  -ArgumentList @('run', $Game, '--unimplemented', 'zero', '--execute') `
  -PassThru -RedirectStandardOutput "${log}.out" -RedirectStandardError "${log}.err"
if (-not $proc.WaitForExit($Seconds * 1000)) {
  Write-Host "window elapsed; stopping PID $($proc.Id)"
  Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
  $proc.WaitForExit(5000) | Out-Null
} else { Write-Host "game exited code=$($proc.ExitCode)" }
Get-Process victory -ErrorAction SilentlyContinue | ForEach-Object {
  Stop-Process -Id $_.Id -Force -ErrorAction SilentlyContinue
}
# merge streams
$all = ''
foreach ($p in @("${log}.err", "${log}.out")) { if (Test-Path $p) { $all += (Get-Content $p -Raw -ErrorAction SilentlyContinue) } }
$all | Out-File $log -Encoding utf8
Remove-Item "${log}.err","${log}.out" -Force -ErrorAction SilentlyContinue
Write-Host "DONE alive=$(@(Get-Process victory -ErrorAction SilentlyContinue).Count) log=$log"

# GPU busy attribution from an existing A/B log (no new game run needed).
# Aggregates copystat diagnostic lines over the world-stable segment:
# median / p10 / p90 of each numeric field, so GPU-side work can be split.
#   powershell -ExecutionPolicy Bypass -File tools\gpu-busy.ps1 -Tag mp_off
param(
    [Parameter(Mandatory)][string]$Tag,
    [int]$StableSec = 15
)
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent $PSScriptRoot
$log = Join-Path $root "ab-$Tag.log"
if (-not (Test-Path $log)) { throw "No log: $log" }
$raw = Get-Content $log

# logical lines: timestamped start + wrapped continuations
$logical = New-Object System.Collections.Generic.List[string]
foreach ($ln in $raw) {
  if ($ln -match '^\d{4}-\d\d-\d\dT[\d:.]+Z') { $logical.Add($ln) }
  elseif ($logical.Count -gt 0) { $logical[$logical.Count-1] = $logical[$logical.Count-1] + ' ' + $ln.Trim() }
}
# world entry: 3 consecutive frame rows with draws>=3000
$t0 = $null; $run = 0
foreach ($L in $logical) {
  $tsm = [regex]::Match($L, '^([\d]{4}-\d\d-\d\dT[\d:.]+)Z')
  if (-not $tsm.Success) { continue }
  if ($L -match 'INFO victory_gpu::host: [\d.]+ fps' -and $L -match '(\d+) draws/frame') {
    $d = [int]$Matches[1]
    if ($d -ge 3000) { $run++ } else { $run = 0 }
    if ($run -ge 3) { $t0 = [datetime]::Parse($tsm.Groups[1].Value); break }
  }
}
$stable = $(if($t0){$t0.AddSeconds($StableSec)}else{$null})

# collect stable-segment lines by kind
$copiesLines=@(); $acctLines=@(); $waitLines=@(); $wholeLines=@()
$byWorkLines=@(); $byCmdAllLines=@(); $byCmdLines=@()
foreach ($L in $logical) {
  $tsm = [regex]::Match($L, '^([\d]{4}-\d\d-\d\dT[\d:.]+)Z')
  if (-not $tsm.Success) { continue }
  if ($stable -and [datetime]::Parse($tsm.Groups[1].Value) -lt $stable) { continue }
  if ($L -match 'copies per frame:') { $copiesLines += $L }
  elseif ($L -match 'frame account per frame:') { $acctLines += $L }
  elseif ($L -match 'waiting for the card per frame:') { $waitLines += $L }
  elseif ($L -match 'copied whole \(memory not watched\):') { $wholeLines += $L }
  elseif ($L -match "the card's time by what ran:") { $byWorkLines += $L }
  elseif ($L -match "the card's time by command \(timing run\), all") { $byCmdAllLines += $L }
  elseif ($L -match "the card's time by command \(timing run\):") { $byCmdLines += $L }
}
function Stats([double[]]$a) {
  if ($a.Count -eq 0) { return [ordered]@{n=0} }
  $s = @($a | Sort-Object)
  return [ordered]@{ n=$s.Count; min=[math]::Round($s[0],1); p10=[math]::Round($s[[int]($s.Count*0.1)],1); med=[math]::Round($s[[int]($s.Count*0.5)],1); p90=[math]::Round($s[[int]($s.Count*0.9)],1); max=[math]::Round($s[-1],1) }
}
# field extractor: regex -> median over all stable lines
function F([object[]]$lines, [string]$re) {
  $vals = @()
  foreach ($L in $lines) { $m=[regex]::Match($L,$re); if($m.Success){$vals += [double]$m.Groups[1].Value} }
  return ,(Stats $vals)
}

$r = [ordered]@{
  tag=$Tag; t0=$(if($t0){$t0.ToString('HH:mm:ss')}else{'never'}); stableFrom=$(if($stable){$stable.ToString('HH:mm:ss')}else{'n/a'})
  lineCounts=[ordered]@{copies=@($copiesLines).Count; account=@($acctLines).Count; wait=@($waitLines).Count; byWork=@($byWorkLines).Count; byCmd=@($byCmdLines).Count}
  copies = [ordered]@{
    submissions      = F $copiesLines '([\d.]+) submissions;'
    titleCopiesMB    = F $copiesLines '\d+ title copies ([\d.]+) MB'
    refreshesMB      = F $copiesLines '\d+ refreshes ([\d.]+) MB'
    runsMs           = F $copiesLines '\d+ runs ([\d.]+) ms'
    movesMs          = F $copiesLines 'moves ([\d.]+) ms'
    watchesMs        = F $copiesLines '\d+ watches ([\d.]+) ms'
    checkedMB        = F $copiesLines '([\d.]+) MB checked'
    unchangedMB      = F $copiesLines '([\d.]+) MB unchanged'
    pageFaults       = F $copiesLines '(\d+) page faults'
    guardFaults      = F $copiesLines '(\d+) guard faults'
  }
  account = [ordered]@{
    untilFirstCallMs = F $acctLines 'after a present ([\d.]+) ms until the first list call'
    untilFirstSubMs  = F $acctLines 'and ([\d.]+) ms until the first submission'
    tailMs           = F $acctLines '([\d.]+) ms from the last submission to the present'
    userMs           = F $acctLines 'ran ([\d.]+) ms user'
    kernelMs         = F $acctLines '\+ ([\d.]+) ms kernel'
    findPiecesMs     = F $acctLines '([\d.]+) ms finding \d+ pieces'
    putBackMs        = F $acctLines '([\d.]+) ms putting them back'
    texUploads       = F $acctLines 'texture uploads: (\d+) recorded'
    texLeftOut       = F $acctLines '\d+ recorded, (\d+) left out'
    resetMs          = F $acctLines 'lists reset in ([\d.]+) ms'
  }
  wait = [ordered]@{
    under2Count   = F $waitLines '([\d.]+) submissions under 2 ms'
    under2Ms      = F $waitLines 'under 2 ms \(([\d.]+) ms\)'
    from2to8Count = F $waitLines '([\d.]+) of 2-8 ms'
    from2to8Ms    = F $waitLines '2-8 ms \(([\d.]+) ms\)'
    from8to32Ms   = F $waitLines '8-32 ms \(([\d.]+) ms\)'
    over32Ms      = F $waitLines 'longer \(([\d.]+) ms\)'
    nothingBackMs = F $waitLines 'nothing back to the title \(([\d.]+) ms'
    longestMs     = F $waitLines 'the longest since the last line: ([\d.]+) ms'
  }
}
# timing-run samples (last, plus all lines for external inspection)
$lastl = { param($a) if(@($a).Count -gt 0){@($a)[-1]}else{''} }
$r.byWhatRanSample  = & $lastl $byWorkLines
$r.byCmdAllSample   = & $lastl $byCmdAllLines
$r.byCmdTopSamples  = @($byCmdLines | Select-Object -Last 40)
@($byCmdLines) | Out-File (Join-Path $root "gpu-busy-$Tag-bycmd.txt") -Encoding utf8
@($byWorkLines)| Out-File (Join-Path $root "gpu-busy-$Tag-bywork.txt") -Encoding utf8

$r | ConvertTo-Json -Depth 8 | Out-File (Join-Path $root "gpu-busy-$Tag.json") -Encoding utf8
Write-Host "=== GPU BUSY $Tag stable=$($r.stableFrom) lines=$($r.lineCounts.copies)/$($r.lineCounts.account)/$($r.lineCounts.wait) ==="
Write-Host ($r.copies | ConvertTo-Json -Depth 4 -Compress)
Write-Host ($r.account | ConvertTo-Json -Depth 4 -Compress)
Write-Host ($r.wait | ConvertTo-Json -Depth 4 -Compress)
Write-Host "BY CMD ALL: $($r.byCmdAllSample)"
Write-Host "json=gpu-busy-$Tag.json"

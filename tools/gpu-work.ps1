# Decompose "the card's time by what ran:" lines from a log's world-stable segment.
# Each line: ms/frame, submissions/frame, #lists, and the pipeline kinds in that wait.
#   powershell -ExecutionPolicy Bypass -File tools\gpu-work.ps1 -Tag ip_l2
param(
    [Parameter(Mandatory)][string]$Tag,
    [int]$StableSec = 15,
    [int]$Top = 25
)
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent $PSScriptRoot
$log = Join-Path $root "ab-$Tag.log"
if (-not (Test-Path $log)) { throw "No log: $log" }
$raw = Get-Content $log

# logical lines
$logical = New-Object System.Collections.Generic.List[string]
foreach ($ln in $raw) {
  if ($ln -match '^\d{4}-\d\d-\d\dT[\d:.]+Z') { $logical.Add($ln) }
  elseif ($logical.Count -gt 0) { $logical[$logical.Count-1] = $logical[$logical.Count-1] + ' ' + $ln.Trim() }
}
# world entry via draws>=3000 x3
$t0=$null; $run=0
foreach($L in $logical){
  $tsm=[regex]::Match($L,'^([\d]{4}-\d\d-\d\dT[\d:.]+)Z'); if(-not $tsm.Success){continue}
  if($L -match 'INFO victory_gpu::host: [\d.]+ fps' -and $L -match '(\d+) draws/frame'){
    $d=[int]$Matches[1]; if($d -ge 3000){$run++}else{$run=0}
    if($run -ge 3){$t0=[datetime]::Parse($tsm.Groups[1].Value);break}
  }
}
$stable=$(if($t0){$t0.AddSeconds($StableSec)}else{$null})

# parse by-work lines in stable segment, bucket by pipeline-kind signature
$buckets=@{}
$nLines=0
$sumAllMs=0.0
foreach($L in $logical){
  $tsm=[regex]::Match($L,'^([\d]{4}-\d\d-\d\dT[\d:.]+)Z'); if(-not $tsm.Success){continue}
  if($stable -and [datetime]::Parse($tsm.Groups[1].Value) -lt $stable){continue}
  if($L -notmatch "the card's time by what ran: ([\d.]+) ms a frame in ([\d.]+) submissions a frame: (\d+) lists, pipelines \{(.*)\}"){continue}
  $nLines++
  $ms=[double]$Matches[1]; $subs=[double]$Matches[2]; $lists=[int]$Matches[3]; $pipes=$Matches[4]
  $sumAllMs += $ms
  # classify by pipeline tokens present
  $kinds=@()
  if($pipes -match '\[vertex'){$kinds+='vertex'}
  if($pipes -match '\[pixel'){$kinds+='pixel'}
  if($pipes -match '\[compute'){$kinds+='compute'}
  if($pipes -match '\[mesh'){$kinds+='mesh'}
  if($pipes -match '\[ray'){$kinds+='ray'}
  if($kinds.Count -eq 0){$sig='none'}else{$sig=($kinds | Sort-Object) -join '+'}
  if(-not $buckets.ContainsKey($sig)){$buckets[$sig]=[pscustomobject]@{sig=$sig;n=0;sumMs=0.0;maxMs=0.0;sumSubs=0.0;sumLists=0}}
  $b=$buckets[$sig]; $b.n++; $b.sumMs+=$ms; if($ms -gt $b.maxMs){$b.maxMs=$ms}; $b.sumSubs+=$subs; $b.sumLists+=$lists
}
$rows=@($buckets.Values | Sort-Object -Property sumMs -Descending)
$out=@()
foreach($b in $rows){
  $out += [pscustomobject]@{
    pipelineKinds=$b.sig; lines=$b.n
    sumMs=[math]::Round($b.sumMs,1)
    avgMsPerLine=[math]::Round($b.sumMs/$b.n,2)
    maxMs=[math]::Round($b.maxMs,1)
    pctOfAllMs=$(if($sumAllMs -gt 0){[math]::Round(100*$b.sumMs/$sumAllMs,1)}else{0})
    avgSubsPerLine=[math]::Round($b.sumSubs/$b.n,2)
    avgListsPerLine=[math]::Round($b.sumLists/$b.n,2)
  }
}
$r=[ordered]@{tag=$Tag;t0=$(if($t0){$t0.ToString('HH:mm:ss')}else{'never'});stableFrom=$(if($stable){$stable.ToString('HH:mm:ss')}else{'n/a'});nLines=$nLines;sumAllMs=[math]::Round($sumAllMs,1);note='sum of per-line ms/frame (lines overlap windows; for relative share only)';byKind=$out}
$r|ConvertTo-Json -Depth 6|Out-File (Join-Path $root "gpu-work-$Tag.json") -Encoding utf8
Write-Host "=== GPU WORK $Tag stable=$($r.stableFrom) lines=$nLines sumMs=$($r.sumAllMs) ==="
$out | Format-Table -AutoSize | Out-String -Width 200 | Write-Host
Write-Host "json=gpu-work-$Tag.json"

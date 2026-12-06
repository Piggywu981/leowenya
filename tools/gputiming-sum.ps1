# Aggregate the GPU_TIMING "by command" totals over the world-stable segment.
#   powershell -ExecutionPolicy Bypass -File tools\gputiming-sum.ps1 -Tag gputiming
param(
    [Parameter(Mandatory)][string]$Tag,
    [string]$Source = '',        # defaults to ab-<Tag>.log (or .log.err if not merged)
    [int]$StableSec = 15
)
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent $PSScriptRoot
if(-not $Source){ $Source = Join-Path $root "ab-$Tag.log"; if(-not(Test-Path $Source)){$Source=Join-Path $root "ab-$Tag.log.err"} }
$raw = Get-Content $Source -Raw
$logical = New-Object System.Collections.Generic.List[string]
foreach($ln in ([regex]::Split($raw,"`r?`n"))){
  if($ln -match '^\d{4}-\d\d-\d\dT[\d:.]+Z'){$logical.Add($ln)}
  elseif($logical.Count -gt 0){$logical[$logical.Count-1]=$logical[$logical.Count-1]+' '+$ln.Trim()}
}
# world entry: 3 frame rows draws>=3000
$t0=$null;$run=0
foreach($L in $logical){
  $tsm=[regex]::Match($L,'^([\d]{4}-\d\d-\d\dT[\d:.]+)Z');if(-not $tsm.Success){continue}
  if($L -match 'INFO victory_gpu::host: [\d.]+ fps' -and $L -match '(\d+) draws/frame'){
    $d=[int]$Matches[1];if($d -ge 3000){$run++}else{$run=0}
    if($run -ge 3){$t0=[datetime]::Parse($tsm.Groups[1].Value);break}
  }
}
$stable=$(if($t0){$t0.AddSeconds($StableSec)}else{$null})
function Stats([double[]]$a){if($a.Count -eq 0){return [ordered]@{n=0}};$s=@($a|Sort-Object);return [ordered]@{n=$s.Count;min=[math]::Round($s[0],1);med=[math]::Round($s[[int]($s.Count*0.5)],1);max=[math]::Round($s[-1],1)}}

$tot=0.0; $cols=@{}; $n=0
foreach($L in $logical){
  $tsm=[regex]::Match($L,'^([\d]{4}-\d\d-\d\dT[\d:.]+)Z');if(-not $tsm.Success){continue}
  if($stable -and [datetime]::Parse($tsm.Groups[1].Value) -lt $stable){continue}
  if($L -notmatch "all (\d+) kinds together: ([\d.]+) ms a frame; by first word: (.*)"){continue}
  $n++; $tot += [double]$Matches[2]
  $pairs = $Matches[3]
  foreach($m in [regex]::Matches($pairs,'([a-z]+) ([\d.]+) ms in (\d+)')){
    $w=$m.Groups[1].Value; $ms=[double]$m.Groups[2].Value
    if(-not $cols.ContainsKey($w)){$cols[$w]=@()}
    $cols[$w] += $ms
  }
}
$byKind=[ordered]@{}
foreach($k in ($cols.Keys | Sort-Object)){
  $v=$cols[$k]
  $byKind[$k]=[ordered]@{ msMed=[pscustomobject](Stats $v); sharePct=$(if($tot -gt 0){[math]::Round(100*(($v|Measure-Object -Average).Average*$n)/$tot,1)}else{0}) }
}
$r=[ordered]@{tag=$Tag;source=$Source;t0=$(if($t0){$t0.ToString('HH:mm:ss')}else{'never'});stableFrom=$(if($stable){$stable.ToString('HH:mm:ss')}else{'n/a'});windows=$n;totalMsPerFrameMed=[pscustomobject](Stats @($tot));byFirstWord=$byKind}
$r|ConvertTo-Json -Depth 8|Out-File (Join-Path $root "gputiming-sum-$Tag.json") -Encoding utf8
Write-Host "=== GPUTIMING SUM $Tag stable=$($r.stableFrom) windows=$n ==="
foreach($k in ($byKind.Keys|Sort-Object)){
  $b=$byKind[$k]
  Write-Output ("{0,-12} med={1,8} ms/frame  share={2}%" -f $k,$b.msMed.med,$b.sharePct)
}
Write-Host "json=gputiming-sum-$Tag.json"

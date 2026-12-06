param([string[]]$Tags = @('mp_off','ip_base'))
$root = Split-Path -Parent $PSScriptRoot
function med($a){ if($a.Count -eq 0){return 0}; $s=@($a|Sort-Object); return [math]::Round($s[[int]($s.Count*0.5)],2) }
foreach($tag in $Tags){
  $f = Join-Path $root "ab-$tag.log"
  if(-not (Test-Path $f)){ Write-Output "[$tag] MISSING"; continue }
  $raw = Get-Content $f -Raw
  # logical lines: timestamp starts a line, continuations append
  $lines = [System.Collections.Generic.List[string]]::new()
  $buf = ''
  foreach($ln in [regex]::Split($raw,"`r?`n")){
    if($ln -match '^\d{4}-\d\d-\d\dT[\d:.]+Z'){ if($buf){$lines.Add($buf)}; $buf=$ln }
    elseif($buf){ $buf = $buf + ' ' + $ln.Trim() }
  }
  if($buf){$lines.Add($buf)}
  # find world t0: 3 consecutive frames draws>=3000
  $t0=$null; $run=0
  foreach($L in $lines){
    $ts=[regex]::Match($L,'^([\d]{4}-\d\d-\d\dT[\d:.]+)Z'); if(-not $ts.Success){continue}
    if($L -match 'INFO victory_gpu::host: [\d.]+ fps' -and $L -match '(\d+) draws/frame'){
      $d=[int]$Matches[1]; if($d -ge 3000){$run++}else{$run=0}
      if($run -ge 3){$t0=[datetime]::Parse($ts.Groups[1].Value); break}
    }
  }
  $stable = if($t0){$t0.AddSeconds(15)}else{[datetime]::MaxValue}
  $B = @{}  # settled-for counts
  $W = @{}  # waited ms
  function addTo($h,$k,$v){ if(-not $h.ContainsKey($k)){$h[$k]=[System.Collections.Generic.List[double]]::new()}; $h[$k].Add([double]$v) }
  $frameMs=@(); $gpuMs=@(); $subAhead=@(); $settles=@(); $flights=@(); $waitMs=@(); $inAir=@()
  foreach($L in $lines){
    $ts=[regex]::Match($L,'^([\d]{4}-\d\d-\d\dT[\d:.]+)Z'); if(-not $ts.Success){continue}
    if([datetime]::Parse($ts.Groups[1].Value) -lt $stable){continue}
    if($L -match 'submissions sent ahead per frame: ([\d.]+) in ([\d.]+) settles \(([\d.]+) flights each time\), ([\d.]+) ms waiting for the card in them; settled for: a synchronous submission or present ([\d.]+), the card had run them ([\d.]+), a wait for a memory value ([\d.]+), title memory changed under shader writes ([\d.]+), title memory read ([\d.]+) \(by a buffer copy ([\d.]+), a fill of upload memory ([\d.]+), a texture ([\d.]+)\), a step of ours ([\d.]+), (\d+) lists in the air ([\d.]+), bottom-of-pipe writes.*? ([\d.]+), a blocking fence wait ([\d.]+);'){
      $subAhead+=[double]$Matches[1]; $settles+=[double]$Matches[2]; $flights+=[double]$Matches[3]; $waitMs+=[double]$Matches[4]
      addTo $B 'sync' $Matches[5]; addTo $B 'card_done' $Matches[6]; addTo $B 'value' $Matches[7]; addTo $B 'stale' $Matches[8]; addTo $B 'read' $Matches[9]
      addTo $B 'read_buffer' $Matches[10]; addTo $B 'read_fill' $Matches[11]; addTo $B 'read_texture' $Matches[12]
      addTo $B 'run' $Matches[13]; $inAir+=[double]$Matches[15]; addTo $B 'most' $Matches[15]
      addTo $B 'writes' $Matches[16]; addTo $B 'fence' $Matches[17]
    }
    if($L -match 'of the waiting for the card in settles, per frame, by what settled: a synchronous submission or present ([\d.]+) ms, the card had run them ([\d.]+), a wait for a memory value ([\d.]+), title memory changed under shader writes ([\d.]+), title memory read ([\d.]+), a step of ours ([\d.]+), lists in the air ([\d.]+), bottom-of-pipe writes ([\d.]+), a blocking fence wait ([\d.]+)'){
      addTo $W 'sync' $Matches[1]; addTo $W 'card_done' $Matches[2]; addTo $W 'value' $Matches[3]; addTo $W 'stale' $Matches[4]; addTo $W 'read' $Matches[5]
      addTo $W 'run' $Matches[6]; addTo $W 'most' $Matches[7]; addTo $W 'writes' $Matches[8]; addTo $W 'fence' $Matches[9]
    }
    if($L -match 'INFO victory_gpu::host: [\d.]+ fps, ([\d.]+) ms/frame \(([\d.]+) preparing:.*?; ([\d.]+) on the GPU;'){
      $frameMs+=[double]$Matches[1]; $gpuMs+=[double]$Matches[3]
    }
  }
  Write-Output "=== $tag  t0=$t0  stableFrom=$stable ==="
  Write-Output ("subLines n={0}  waitLines n={1}  frameLines n={2}" -f $settles.Count,$W['sync'].Count,$frameMs.Count)
  Write-Output ("frameMs med={0}  gpuField('on the GPU') med={1}  subAhead/frame med={2}  settles/frame med={3}  flights/settle med={4}  inAir(most) med={5}" -f (med $frameMs),(med $gpuMs),(med $subAhead),(med $settles),(med $flights),(med $inAir))
  Write-Output '-- settled for (counts/frame, med) --'
  foreach($k in 'sync','card_done','value','stale','read','read_buffer','read_fill','read_texture','run','most','writes','fence'){ if($B.ContainsKey($k)){ $s=@($B[$k]); Write-Output ("  {0,-12} med={1,8} sum={2,10} n={3}" -f $k,(med $s),[math]::Round(($s|Measure-Object -Sum).Sum,1),$s.Count) } }
  Write-Output '-- of the waiting (ms/frame, med) --'
  foreach($k in 'sync','card_done','value','stale','read','run','most','writes','fence'){ if($W.ContainsKey($k)){ $s=@($W[$k]); Write-Output ("  {0,-12} med={1,8} n={2}" -f $k,(med $s),$s.Count) } }
}

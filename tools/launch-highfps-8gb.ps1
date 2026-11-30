param(
  [string]$GameExe,
  [string]$VictoryExe = (Join-Path $PSScriptRoot '..\target\release\victory.exe'),
  [string]$DataDir = (Join-Path $env:LOCALAPPDATA 'VIctory-NVIDIA\highfps-8gb\data'),
  [string]$CacheDir = (Join-Path $env:LOCALAPPDATA 'VIctory-NVIDIA\highfps-8gb\cache'),
  [switch]$PreviewOnly
)

$ErrorActionPreference = 'Stop'
if ([string]::IsNullOrWhiteSpace($GameExe)) { throw 'GameExe is required' }
if (-not (Test-Path -LiteralPath $GameExe)) { throw "game executable not found: $GameExe" }
if (-not $PreviewOnly -and -not (Test-Path -LiteralPath $VictoryExe)) { throw "victory executable not found: $VictoryExe" }

New-Item -ItemType Directory -Path $DataDir, $CacheDir -Force | Out-Null
$env:VICTORY_GAME_DIR = [System.IO.Path]::GetDirectoryName($GameExe)
$env:VICTORY_DATA_DIR = $DataDir
$env:VICTORY_CACHE_DIR = $CacheDir
$env:VICTORY_D3D12_DRED = '1'

$victoryArgs = @(
  'play', $GameExe,
  '--series-s',
  '--fg-type', 'dlss',
  '--fps', '30',
  '--set', 'VICTORY_TEXTURE_FILL=1',
  '--set', 'VICTORY_TEXTURE_NO_WAIT=1',
  '--set', 'VICTORY_OWNERLESS_VIEWS=1',
  '--set', 'VICTORY_VIEW_REMAP=1',
  '--set', 'VICTORY_STREAMLINE_PRESENT=0',
  '--set', 'VICTORY_TEARING=1',
  '--set', 'VICTORY_WATER_LIGHT=1',
  '--set', 'VICTORY_ALLOCATOR_TRIM=1',
  '--set', 'VICTORY_BUDGET_PACK=1',
  '--set', 'VICTORY_KEEP_FREED=1',
  '--set', 'VICTORY_TEXTURE_POOL=1',
  '--set', 'VICTORY_AMBIENT=0.8',
  '--set', 'VICTORY_AMBIENT_AIR=1.5',
  '--set', 'VICTORY_AMBIENT_SPECULAR=1',
  '--set', 'VICTORY_SLOT_EVICT=1',
  '--set', 'VICTORY_SLOT_EVICT_PERCENT=85',
  '--set', 'VICTORY_SLOT_EVICT_LOW_PERCENT=60',
  '--set', 'VICTORY_SLOT_EVICT_MB=512',
  '--set', 'VICTORY_WC_NO_BACK_MIN_KB=1024',
  '--set', 'VICTORY_WARMUP_RESTART=0',
  '--framegen', '2',
  '--set', 'VICTORY_ASYNC_SUBMIT=1',
  '--set', 'VICTORY_TEXTURE_CATCHUP=1',
  '--set', 'VICTORY_TEXTURE_STAGE_MS=32',
  '--set', 'VICTORY_LEVELS_ON_DEMAND=1',
  '--set', 'VICTORY_TEXTURE_ROOM_PERCENT=65',
  '--set', 'VICTORY_CARD_ROOM_FOR_BUFFERS=1',
  '--set', 'VICTORY_THIN=1',
  '--set', 'VICTORY_JOIN_PARTS=8',
  '--set', 'VICTORY_LATE_WAIT=3',
  '--dlss', 'performance',
  '--set', 'VICTORY_DLSS_MODE=performance',
  '--set', 'VICTORY_GPU_RO_SKIP=1',
  '--set', 'VICTORY_RELAY_COPY=1',
  '--set', 'VICTORY_WIDE_BACK=1',
  '--set', 'VICTORY_CARD_REHASH_RUNS=1',
  '--set', 'VICTORY_JOIN_COPIES=1',
  '--set', 'VICTORY_CARD_STEPS=2',
  '--set', 'VICTORY_CARD_BUFFERS_MIN_KB=64',
  '--set', 'VICTORY_INDIRECT_WINDOW=1',
  '--set', 'VICTORY_INDIRECT_BATCH=2',
  '--set', 'VICTORY_UPLOAD_AHEAD=1',
  '--set', 'VICTORY_SHOW_AFTER=1',
  '--set', 'VICTORY_MAP_THREADS=1',
  '--set', 'VICTORY_WC_NO_BACK=1',
  '--set', 'VICTORY_SOFT_VIEWS=copies',
  '--set', 'VICTORY_RIPE_BLOCKS=0',
  '--set', 'VICTORY_POOL_SMALL=1',
  '--set', 'VICTORY_PRELUDE_UPLOADS=1',
  '--set', 'VICTORY_SHOW_NEW_LATER=1',
  '--set', 'VICTORY_TABLED_REREAD=1',
  '--set', 'VICTORY_QUEUE_HOST_TEXTURES=0',
  '--set', 'VICTORY_HEAP_SYNC_FIRST=1',
  '--set', 'VICTORY_SYNC_IN_PLACE=1',
  '--set', 'VICTORY_SPANS_QUICK=1',
  '--set', 'VICTORY_SYNC_FINE=1',
  '--set', 'VICTORY_HEAP_SYNC_AT_SUBMIT=1',
  '--set', 'VICTORY_TEXSPK_PASS_MS=8',
  '--set', 'VICTORY_PASSES_HOT=1',
  '--set', 'VICTORY_HELPER_PRIORITY=1',
  '--set', 'VICTORY_EARLY_DEPTH=1',
  '--set', 'VICTORY_PIPELINE_BOOK=1'
)

if ($PreviewOnly) {
  [pscustomobject]@{
    victoryExe = $VictoryExe
    dataDir = $DataDir
    cacheDir = $CacheDir
    args = $victoryArgs
  } | ConvertTo-Json -Depth 4
  return
}

$process = Start-Process -FilePath $VictoryExe -ArgumentList $victoryArgs -WorkingDirectory ([System.IO.Path]::GetDirectoryName($GameExe)) -PassThru
[pscustomobject]@{
  pid = $process.Id
  victoryExe = $VictoryExe
  dataDir = $DataDir
  cacheDir = $CacheDir
} | ConvertTo-Json

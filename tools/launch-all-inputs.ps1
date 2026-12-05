param(
  [string]$GameExe = 'G:\Leonida\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe',
  [string]$VictoryExe = (Join-Path $PSScriptRoot '..\target\release\victory.exe'),
  [string]$DataDir = (Join-Path $env:LOCALAPPDATA 'VIctory-NVIDIA\highfps-8gb\data'),
  [string]$CacheDir = (Join-Path $env:LOCALAPPDATA 'VIctory-NVIDIA\highfps-8gb\cache'),
  [ValidateSet('coexist', 'native')][string]$InputMode = 'coexist',
  [ValidateSet('series-s', 'series-x')][string]$Console = 'series-s',
  [ValidateSet('off', 'dlaa', 'quality', 'balanced', 'performance', 'ultraperformance')][string]$Dlss = 'performance',
  [ValidateSet('1440', '1080to1440', '4k')][string]$Res = '1440',
  [ValidateSet('off', 'hydra', 'low', 'custom')][string]$Detail = 'off',
  [string]$LodScale = '',
  [string]$SmallCull = '',
  [string]$VehicleLodBias = '',
  [string]$Set = '',
  [ValidateSet('', 'trap', 'zero')][string]$Unimplemented = '',
  [switch]$GamepadLog,
  [switch]$PreviewOnly
)

# All optimizations on + keyboard, mouse and controller at the same time.
#
# Input modes (from crates\victory-hle\src\modules\gameinput.rs):
#   coexist (default): VICTORY_CONTROLS stays Auto and VICTORY_MNK stays off.
#     - Keyboard drives the pad through fallback_key() (WASD, Space=A, ...; pad.rs:71-98),
#       always on, no switch needed.
#     - Mouse capture (VICTORY_MOUSE_CAPTURE=1) turns mouse motion into the right stick and
#       LMB/RMB into RT/LT (VICTORY_MOUSE_STICK, gameinput.rs:467-473).
#     - XInput pads keep slot 0; VICTORY_DUALSENSE=1 / VICTORY_GENERIC_PADS=1 also read
#       PlayStation and generic HID pads. All three sources are merged (one_pad, Hub::update).
#     => Xbox pad + keyboard + mouse all work together. This is the one to use for a normal
#        Xbox/PC controller.
#   native: VICTORY_MNK=1 + VICTORY_NATIVE_MOUSE=1 for 1:1 raw mouse aiming and the full
#     bindings.ini key map (gameinput.rs:1820-1825, README.md:200-223). MNK owns gameplay
#     slot 0, so an XInput (Xbox) pad is used for F1 menu navigation only (gameinput.rs:2815,
#     2843-2847). Sony DualSense / generic HID pads can still play because they take the
#     slots MNK leaves empty (gameinput.rs:2816-2834).
#     => use this for a DualSense/generic pad + native mouse, or keyboard/mouse alone.
# VICTORY_GAMEPAD_LOG=1 (-GamepadLog) prints, per slot, which XInput path answered once.
#
# Console and picture (play.rs:557-597):
#   series-s (default): --series-s, a 1280x720 scene; the DLSS mode is derived from the menu's
#     VICTORY_MENU_S_RES, so this script writes the matching size (quality 720, balanced 626,
#     performance 540, ultraperformance 360).
#   series-x: no --series-s; --res 1440 sets VICTORY_NATIVE_1440P, so the scene is 2560x1440 and
#     DLSS balanced renders about 1485x835 into it.
# The F1 menu's file is read first and wins over both --series-s and --dlss (play.rs:557-560),
# so this script writes the console, DLSS mode and resolution lines there before starting (the
# previous file is kept beside it as .bak).

$ErrorActionPreference = 'Stop'
if (-not (Test-Path -LiteralPath $GameExe)) { throw "game executable not found: $GameExe" }
if (-not $PreviewOnly -and -not (Test-Path -LiteralPath $VictoryExe)) { throw "victory executable not found: $VictoryExe" }

New-Item -ItemType Directory -Path $DataDir, $CacheDir -Force | Out-Null
$env:VICTORY_GAME_DIR = [System.IO.Path]::GetDirectoryName($GameExe)
$env:VICTORY_DATA_DIR = $DataDir
$env:VICTORY_CACHE_DIR = $CacheDir
$env:VICTORY_D3D12_DRED = '1'

# The Series S scene size for each DLSS mode (play.rs:228 S_SIZES), and the room the texture
# stack gets: the Series X 1440p scene wants more of an 8 GB card than the Series S 720p one.
$sSizes = @{ 'quality' = '720'; 'balanced' = '626'; 'performance' = '540'; 'ultraperformance' = '360' }
$textureRoom = if ($Console -eq 'series-x') { '60' } else { '65' }

$victoryArgs = @(
  'play', $GameExe,
  '--fg-type', 'dlss',
  '--fps', '30',
  # Submission and copy machinery
  '--set', 'VICTORY_TEXTURE_FILL=1',
  '--set', 'VICTORY_TEXTURE_NO_WAIT=1',
  '--set', 'VICTORY_OWNERLESS_VIEWS=1',
  '--set', 'VICTORY_VIEW_REMAP=1',
  '--set', 'VICTORY_STREAMLINE_PRESENT=0',
  '--set', 'VICTORY_TEARING=1',
  '--set', 'VICTORY_WATER_LIGHT=1',
  # Memory stack: slot eviction is essential on this 8 GB card (crash note in
  # docs/highfps-8gb-profile.md); allocator trim and budget pack stay on.
  '--set', 'VICTORY_ALLOCATOR_TRIM=1',
  '--set', 'VICTORY_BUDGET_PACK=1',
  '--set', 'VICTORY_KEEP_FREED=1',
  '--set', 'VICTORY_TEXTURE_POOL=1',
  '--set', 'VICTORY_SLOT_EVICT=1',
  '--set', 'VICTORY_SLOT_EVICT_PERCENT=85',
  '--set', 'VICTORY_SLOT_EVICT_LOW_PERCENT=60',
  '--set', 'VICTORY_SLOT_EVICT_MB=512',
  '--set', 'VICTORY_WC_NO_BACK_MIN_KB=1024',
  '--set', 'VICTORY_WARMUP_RESTART=0',
  # Frame generation + DLSS, with room held back for FG
  '--framegen', '2',
  '--set', 'VICTORY_ASYNC_SUBMIT=1',
  '--set', 'VICTORY_TEXTURE_CATCHUP=1',
  '--set', 'VICTORY_TEXTURE_STAGE_MS=32',
  '--set', 'VICTORY_LEVELS_ON_DEMAND=1',
  '--set', "VICTORY_TEXTURE_ROOM_PERCENT=$textureRoom",
  '--set', 'VICTORY_CARD_ROOM_FOR_BUFFERS=1',
  '--set', 'VICTORY_THIN=1',
  '--set', 'VICTORY_JOIN_PARTS=8',
  '--set', 'VICTORY_LATE_WAIT=3',
  '--dlss', $Dlss,
  '--set', "VICTORY_DLSS_MODE=$Dlss",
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
  # Lighting without the title's ray tracing
  '--set', 'VICTORY_AMBIENT=0.8',
  '--set', 'VICTORY_AMBIENT_AIR=1.5',
  '--set', 'VICTORY_AMBIENT_SPECULAR=1',
  '--set', 'VICTORY_EARLY_DEPTH=1',
  '--set', 'VICTORY_PIPELINE_BOOK=1'
)

# The console: --series-s is the Series S profile; Series X is the default and takes --res.
if ($Console -eq 'series-s') { $victoryArgs += @('--series-s') } else { $victoryArgs += @('--res', $Res) }

# Both modes force CONTROLS back to AUTO: the F1 menu may have saved "dualsense", which blanks
# the keyboard (gameinput.rs:2872). An empty value means AUTO in the menu (menu.rs:248) and in
# controls() (gameinput.rs:1067); --set wins over the saved menu (play.rs:514-519).
$victoryArgs += @('--set', 'VICTORY_CONTROLS=')
if ($InputMode -eq 'coexist') {
  # VICTORY_MNK=0 overrides a menu-saved MNK=1; MNK would evict the XInput pad from the game slot
  # (gameinput.rs:2815). An empty VICTORY_MNK_BINDINGS keeps mnk::enabled() false even if an old
  # bindings reference lingers, so the pad owns slot 0. Keyboard still maps through fallback_key().
  $victoryArgs += @(
    '--set', 'VICTORY_MNK=0',
    '--set', 'VICTORY_MNK_BINDINGS=',
    '--set', 'VICTORY_MOUSE_CAPTURE=1',
    '--set', 'VICTORY_MOUSE_WARP=1',
    '--set', 'VICTORY_MOUSE_STICK=1',
    '--set', 'VICTORY_ONE_PAD=1',
    '--set', 'VICTORY_GENERIC_PADS=1',
    '--set', 'VICTORY_DUALSENSE=1'
  )
  $note = 'coexist: keyboard + mouse + Xbox/PC pad together (mouse motion = right stick, LMB/RMB = RT/LT).'
} else {
  # Native 1:1 mouse through bindings.ini. An XInput pad drops to F1-menu only; Sony/generic
  # HID pads still play in the slots MNK leaves free.
  $victoryArgs += @(
    '--set', 'VICTORY_MNK=1',
    '--set', 'VICTORY_NATIVE_MOUSE=1',
    '--set', 'VICTORY_MOUSE_CAPTURE=1',
    '--set', 'VICTORY_ONE_PAD=1',
    '--set', 'VICTORY_GENERIC_PADS=1',
    '--set', 'VICTORY_DUALSENSE=1'
  )
  $note = 'native: 1:1 mouse + bindings.ini keys + Sony/generic pad; an Xbox pad navigates F1 only.'
}
if ($GamepadLog) { $victoryArgs += @('--set', 'VICTORY_GAMEPAD_LOG=1') }

# What a call to a console function we haven't written does (victory run --unimplemented,
# apps/victory/src/main.rs:352-357, read by the loader's import table):
#   (empty, the default): pass nothing, so the runtime's own choice stands, which is trap.
#   trap: stop on the first such call, so a missing import shows up as a stop with a stack instead
#     of a silent zero. The launcher's Diagnostics page offers this when reporting a fault.
#   zero: log once per import and hand back zero, which keeps running where the title survives it.
if ($Unimplemented) { $victoryArgs += @('--unimplemented', $Unimplemented) }

# Level of detail (crates\victory-loader\src\detail.rs): the three values the title's own
# settings hold (lodScale, smallCullThreshold, vehicleLodBias), stored over where
# CSettingsManager::ApplySettings (+0x22434a0) copies them into the globals the engine reads,
# and kept there: the title's LOD start-up stores 1.0 back some 40 s in, so the loader puts
# the value back twice a second. Fewer, cheaper draws for the submitting thread. Hydra measured
# 4,069 -> 2,674 world draws a frame with the hydra set (RTX 3060, 1080p at 0.667 scale).
# What it costs: detailed models stop nearer (1,000 m -> 382 m at 0.35), small objects cull
# sooner, distant vehicles use lower models. Levels: hydra = 0.35 / 2.5 / 0.5,
# low = 0.25 / 3.5 / 1.5, custom = -LodScale / -SmallCull / -VehicleLodBias.
if ($Detail -eq 'hydra') { $LodScale = '0.35'; $SmallCull = '2.5'; $VehicleLodBias = '0.5' }
if ($Detail -eq 'low') { $LodScale = '0.25'; $SmallCull = '3.5'; $VehicleLodBias = '1.5' }
$detailNote = 'detail: the title''s own values (VICTORY_LOD_SCALE / SMALL_CULL / VEHICLE_LOD_BIAS unset)'
if ($Detail -ne 'off') {
  $said = @()
  if ($LodScale) { $victoryArgs += @('--set', "VICTORY_LOD_SCALE=$LodScale"); $said += "scale $LodScale" }
  if ($SmallCull) { $victoryArgs += @('--set', "VICTORY_SMALL_CULL=$SmallCull"); $said += "cull $SmallCull" }
  if ($VehicleLodBias) { $victoryArgs += @('--set', "VICTORY_VEHICLE_LOD_BIAS=$VehicleLodBias"); $said += "vehicle $VehicleLodBias" }
  $detailNote = if ($said.Count) { "detail: $Detail ($($said -join ', '))" } else { 'detail: off (custom given no values)' }
}

$sceneNote = if ($Console -eq 'series-s') {
  $size = if ($sSizes.ContainsKey($Dlss)) { $sSizes[$Dlss] } else { '720' }
  "console: Series S, DLSS $Dlss (scene ${size}p inside)"
} else {
  "console: Series X, --res $Res, DLSS $Dlss (scene 2560x1440, about 1485x835 rendered)"
}

# Switches changed in the launcher's Switches page, as "NAME=VALUE;NAME=VALUE". Each one replaces
# whatever this script would have passed for that name, so the player's value wins wherever the
# script's own line sits. A name the script doesn't set is simply appended; a name that isn't a
# VICTORY_ switch is refused rather than handed to the runtime.
if ($Set) {
  $changed = @()
  foreach ($pair in ($Set -split ';')) {
    $trimmed = $pair.Trim()
    if (-not $trimmed) { continue }
    $name = ($trimmed -split '=', 2)[0].Trim()
    if (-not $name.StartsWith('VICTORY_')) {
      Write-Warning "ignoring '$trimmed': not a VICTORY_ switch"
      continue
    }
    $kept = [System.Collections.Generic.List[string]]::new()
    for ($i = 0; $i -lt $victoryArgs.Count; $i++) {
      if ($victoryArgs[$i] -eq '--set' -and ($i + 1) -lt $victoryArgs.Count -and
          ($victoryArgs[$i + 1] -split '=', 2)[0] -eq $name) { $i++; continue }
      $kept.Add($victoryArgs[$i])
    }
    $victoryArgs = $kept.ToArray()
    $victoryArgs += @('--set', $trimmed)
    $changed += $trimmed
  }
  if ($changed.Count) { Write-Host ('switches from the launcher: ' + ($changed -join ', ')) }
}

if ($PreviewOnly) {
  [pscustomobject]@{
    victoryExe = $VictoryExe
    dataDir = $DataDir
    cacheDir = $CacheDir
    inputMode = $InputMode
    console = $Console
    dlss = $Dlss
    res = $Res
    scene = $sceneNote
    detail = $detailNote
    note = $note
    overrides = $Set
    argCount = $victoryArgs.Count
    args = $victoryArgs
  } | ConvertTo-Json -Depth 4
  return
}

# The menu's file is read before the options and wins over them (play.rs:557-560), so the lines
# this start must not be overridden by are written there. The file the F1 menu saves is left
# whole otherwise; the previous one is kept as .bak.
$menuFile = Join-Path $env:LOCALAPPDATA 'victory\victory-settings.txt'
$menuLines = [System.Collections.Generic.List[string]]::new()
if (Test-Path -LiteralPath $menuFile) {
  foreach ($line in [System.IO.File]::ReadAllLines($menuFile)) { $menuLines.Add($line) }
} else {
  $menuLines.Add('# Saved by the F1 menu; applied over the play settings at every start (an empty value: unset).')
}
function Set-MenuLine([System.Collections.Generic.List[string]]$lines, [string]$key, [string]$value) {
  for ($i = 0; $i -lt $lines.Count; $i++) {
    if ($lines[$i].StartsWith($key + '=')) { $lines[$i] = $key + '=' + $value; return }
  }
  $lines.Add($key + '=' + $value)
}
$menuBefore = $menuLines -join "`n"
Set-MenuLine $menuLines 'VICTORY_MENU_CONSOLE' $Console
Set-MenuLine $menuLines 'VICTORY_MENU_DLSS' $Dlss
Set-MenuLine $menuLines 'VICTORY_MENU_RES' $Res
if ($Console -eq 'series-s' -and $sSizes.ContainsKey($Dlss)) {
  Set-MenuLine $menuLines 'VICTORY_MENU_S_RES' $sSizes[$Dlss]
}
if (($menuLines -join "`n") -ne $menuBefore) {
  if (Test-Path -LiteralPath $menuFile) { Copy-Item -LiteralPath $menuFile -Destination ($menuFile + '.bak') -Force }
  New-Item -ItemType Directory -Path ([System.IO.Path]::GetDirectoryName($menuFile)) -Force | Out-Null
  [System.IO.File]::WriteAllText($menuFile, (($menuLines -join "`r`n") + "`r`n"))
}

Write-Host $note
Write-Host $sceneNote
Write-Host $detailNote
$process = Start-Process -FilePath $VictoryExe -ArgumentList $victoryArgs -WorkingDirectory ([System.IO.Path]::GetDirectoryName($GameExe)) -PassThru
[pscustomobject]@{
  pid = $process.Id
  victoryExe = $VictoryExe
  dataDir = $DataDir
  cacheDir = $CacheDir
  inputMode = $InputMode
  console = $Console
  dlss = $Dlss
} | ConvertTo-Json

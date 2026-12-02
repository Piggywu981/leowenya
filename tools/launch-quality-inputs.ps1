param(
  [string]$GameExe = 'G:\Leonida\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe',
  [string]$VictoryExe = (Join-Path $PSScriptRoot '..\target\release\victory.exe'),
  [string]$DataDir = (Join-Path $env:LOCALAPPDATA 'VIctory-NVIDIA\highfps-8gb\data'),
  [string]$CacheDir = (Join-Path $env:LOCALAPPDATA 'VIctory-NVIDIA\highfps-8gb\cache'),
  [ValidateSet('coexist', 'native')][string]$InputMode = 'coexist',
  [switch]$GamepadLog,
  [switch]$PreviewOnly
)

# Series S profile at DLSS Quality (1280x720 scene -> 1920x1080 out), every optimization on, and
# keyboard, mouse and controller at the same time.
#
# Picture, measured on the RTX 5070 Laptop 8 GB / 32 GB RAM, Xbox build v1.0.2.1, release build,
# 2026-11-30/12-01, in-game (Americas), frame generation 2x:
#   Series S + performance (960x540)  : 20-23 fps, the card's own 6.9 GB, zero over-budget warnings
#   Series S + quality     (1280x720) : 14-15 fps (28-30 presented), 6.3 -> 8.3 GB and rising
#   Series X + quality     (~1707x960):  7-12 fps (14 presented), 6.9 -> 8.0 GB and rising
# This file is the middle one: the picture is clearly sharper than 540, and the frame rate still
# plays. Both larger pictures run past the DXGI budget of 7123 MB and keep borrowing from the PC's
# shared memory, because nothing is actually released: VICTORY_SLOT_EVICT frees 0 textures here
# (this title samples by index, so ~19k idle textures stay protected by a slot a draw reads; see
# docs/highfps-8gb-profile.md:40). 8 GB is the ceiling, and 720 is what fits with headroom for FG.
# For the fastest start use launch-all-inputs.ps1 (performance); launch-foxhound-inputs.ps1 keeps
# the Series X picture as a measurement baseline.
#
# The F1 menu file (victory-settings.txt) may still hold VICTORY_MENU_DLSS=ultraperformance and
# VICTORY_MENU_S_RES=360 from earlier runs. --dlss quality plus the --set below win over that saved
# value (play.rs:514-519), so the run's VICTORY_DLSS_MODE is quality; only the F1 menu's displayed
# choice can look stale until it is saved there.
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

$ErrorActionPreference = 'Stop'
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
  # Frame generation + DLSS quality, with room held back for FG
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
  '--dlss', 'quality',
  '--set', 'VICTORY_DLSS_MODE=quality',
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
  '--set', 'VICTORY_PIPELINE_BOOK=1',
  # Foxhound's 8 GB fix: a texture the card has no room for is built in the PC's memory and
  # read over the bus, instead of staying black while it waits (resource.rs 'pc_room').
  # Copies that go idle move back once the card has room again ('back_to_card').
  # These two lines passed to VictoryProd were the black-face fix; both are now in the default.
  '--set', 'VICTORY_TEXTURES_IN_PC=1',
  '--set', 'VICTORY_TEXTURES_BACK=1'
)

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

if ($PreviewOnly) {
  [pscustomobject]@{
    victoryExe = $VictoryExe
    dataDir = $DataDir
    cacheDir = $CacheDir
    inputMode = $InputMode
    note = $note
    argCount = $victoryArgs.Count
    args = $victoryArgs
  } | ConvertTo-Json -Depth 4
  return
}

Write-Host $note
$process = Start-Process -FilePath $VictoryExe -ArgumentList $victoryArgs -WorkingDirectory ([System.IO.Path]::GetDirectoryName($GameExe)) -PassThru
[pscustomobject]@{
  pid = $process.Id
  victoryExe = $VictoryExe
  dataDir = $DataDir
  cacheDir = $CacheDir
  inputMode = $InputMode
} | ConvertTo-Json

<#
.SYNOPSIS
Builds the current working tree into the canonical development executables.
.DESCRIPTION
The owner's development shortcuts point at:
  target\release\leowenya.exe
  launcher\src-tauri\target\release\leowenya-launcher.exe
Both are rebuilt here with the normal Cargo release profile and the `dev`
build identity, independent of CARGO_TARGET_DIR or alternate release staging
folders. A normal `cargo build --release` for either package writes the same
paths. scripts\build-release.ps1 also refreshes them after every successful
release build so using another TargetDir can no longer leave them stale.
#>
[CmdletBinding()]
param(
    [switch]$SkipFrontend
)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$coreExe = Join-Path $repo 'target\release\leowenya.exe'
$launcherDir = Join-Path $repo 'launcher'
$launcherTarget = Join-Path $launcherDir 'src-tauri\target'
$launcherExe = Join-Path $launcherTarget 'release\leowenya-launcher.exe'

if (-not $SkipFrontend) {
    & pnpm --dir $launcherDir build
    if ($LASTEXITCODE -ne 0) { throw "Launcher frontend build failed ($LASTEXITCODE)." }
}

# An explicitly passed --target-dir wins over inherited CARGO_TARGET_DIR. Clear
# release-only environment so local development always uses Cargo.toml and a
# paired `dev` identity (the launcher accepts any core when its own id is dev).
foreach ($name in 'CARGO_TARGET_DIR', 'RUSTFLAGS', 'CARGO_ENCODED_RUSTFLAGS',
    'CARGO_PROFILE_RELEASE_LTO', 'CARGO_PROFILE_RELEASE_CODEGEN_UNITS') {
    Remove-Item "Env:$name" -ErrorAction SilentlyContinue
}
$env:LEOWENYA_BUILD_ID = 'dev'
$env:LEOWENYA_SOURCE_COMMIT = (& git -C $repo rev-parse --short=12 HEAD 2>$null)
if ($LASTEXITCODE -ne 0) { $env:LEOWENYA_SOURCE_COMMIT = 'dev' }

Push-Location $repo
try {
    & cargo build --release --locked --manifest-path (Join-Path $repo 'Cargo.toml') -p leowenya --target-dir (Join-Path $repo 'target')
    if ($LASTEXITCODE -ne 0) { throw "Core development build failed ($LASTEXITCODE)." }

    & cargo build --release --locked --manifest-path (Join-Path $launcherDir 'src-tauri\Cargo.toml') --target-dir $launcherTarget
    if ($LASTEXITCODE -ne 0) { throw "Launcher development build failed ($LASTEXITCODE)." }
} finally {
    Pop-Location
}

foreach ($path in @($coreExe, $launcherExe)) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "Expected development executable missing: $path" }
}
$stamp = 'Leowenya-BUILD-ID:dev;'
foreach ($path in @($coreExe, $launcherExe)) {
    $bytes = [IO.File]::ReadAllBytes($path)
    if (-not [Text.Encoding]::ASCII.GetString($bytes).Contains($stamp)) {
        throw "Not a dev build: $path"
    }
}
$version = (Get-Item -LiteralPath $launcherExe).VersionInfo.ProductVersion
Write-Host "Canonical dev core:     $coreExe"
Write-Host "Canonical dev launcher: $launcherExe (version $version, build dev, source $env:LEOWENYA_SOURCE_COMMIT)"

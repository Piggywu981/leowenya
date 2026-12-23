<#
.SYNOPSIS
Installs Kerosene (ACDevkit's GTA VI trainer menu, on ViceHook) into a Leowenya folder as a
third-party mod plugin. Kerosene is not part of Leowenya and nothing of it is committed to this
repository; this script downloads the official release, verifies its pinned SHA-256 and copies
the loader and the mods folder beside leowenya.exe, the same layout Vodka uses.
.PARAMETER Destination
Folder containing leowenya.exe. Defaults to target\release in this checkout.
.PARAMETER Uninstall
Removes the loader and the Kerosene files from Destination, moving them into a timestamped
Kerosene-backup folder first. Other mods in the same mods folder are left alone.
.EXAMPLE
.\scripts\get-kerosene.ps1
.EXAMPLE
.\scripts\get-kerosene.ps1 -Destination 'D:\Games\Leowenya'
.EXAMPLE
.\scripts\get-kerosene.ps1 -Destination 'D:\Games\Leowenya' -Uninstall
#>
[CmdletBinding(SupportsShouldProcess)]
param(
    [string]$Destination = (Join-Path $PSScriptRoot '..\target\release'),
    [switch]$Uninstall,
    [switch]$Help
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
if ($Help) {
    Get-Help $PSCommandPath -Detailed
    return
}

function Get-FullPath([string]$Path) {
    if ([IO.Path]::IsPathRooted($Path)) { return [IO.Path]::GetFullPath($Path) }
    [IO.Path]::GetFullPath((Join-Path $PWD.Path $Path))
}

function Test-Running {
    $null -ne (Get-Process -Name 'leowenya' -ErrorAction SilentlyContinue | Select-Object -First 1)
}

function Backup-File {
    param([string]$Path, [string]$BackupDir)
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { return }
    New-Item -ItemType Directory -Force -Path $BackupDir | Out-Null
    $name = Split-Path -Leaf $Path
    Copy-Item -LiteralPath $Path -Destination (Join-Path $BackupDir $name) -Force
    Write-Host "  backed up $Path -> $(Join-Path $BackupDir $name)"
}

$Destination = Get-FullPath $Destination
if (-not (Test-Path -LiteralPath (Join-Path $Destination 'leowenya.exe') -PathType Leaf)) {
    throw "leowenya.exe not found in '$Destination'. Pass -Destination with the folder that contains it."
}
if (Test-Running) {
    throw 'leowenya.exe is running. Close the game, then run this again.'
}

$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$backupDir = Join-Path $Destination "Kerosene-backup\$stamp"
$modsDir = Join-Path $Destination 'mods'
$loader = Join-Path $Destination 'xinput1_4.dll'

if ($Uninstall) {
    $targets = @(
        (Join-Path $modsDir 'ViceHook.dll')
        (Join-Path $modsDir 'Kerosene.asi')
        (Join-Path $modsDir 'Kerosene')
        $loader
    )
    $removed = $false
    foreach ($target in $targets) {
        if (-not (Test-Path -LiteralPath $target)) { continue }
        if ($PSCmdlet.ShouldProcess($target, 'Remove Kerosene files')) {
            $name = Split-Path -Leaf $target
            New-Item -ItemType Directory -Force -Path $backupDir | Out-Null
            Move-Item -LiteralPath $target -Destination (Join-Path $backupDir $name) -Force
            Write-Host "removed $target (kept in $backupDir)"
            $removed = $true
        }
    }
    if ((Test-Path -LiteralPath $modsDir) -and -not (Get-ChildItem -LiteralPath $modsDir -Force)) {
        Remove-Item -LiteralPath $modsDir -Force
        Write-Host "removed empty $modsDir"
    }
    if (-not $removed) { Write-Host 'Nothing Kerosene-related was installed in this folder.' }
    return
}

# Pinned official release: https://github.com/ACDevkit/Kerosene/releases/tag/v0.14.5-alpha
$version = '0.14.5-alpha'
$archiveName = "Kerosene-$version-larp.zip"
$archiveSha256 = '499CDBD3E5A0D3D32EBA5689A3531C4BDC996DBF641D42320F0DE3C4D23463EA'
$url = "https://github.com/ACDevkit/Kerosene/releases/download/v$version/$archiveName"
$mirror = $env:LEOWENYA_GITHUB_MIRROR
if ($mirror -and $mirror -ne 'off') {
    $url = $mirror.TrimEnd('/') + '/' + $url
    Write-Host "using download mirror: $mirror"
}

$work = Join-Path $env:TEMP "kerosene-$version"
New-Item -ItemType Directory -Force -Path $work | Out-Null
$archive = Join-Path $work $archiveName
if ($PSCmdlet.ShouldProcess($archive, "Download $url")) {
    if (Get-Command curl.exe -ErrorAction SilentlyContinue) {
        & curl.exe -L --fail --retry 3 -o $archive $url
        if ($LASTEXITCODE -ne 0) { throw "download failed ($LASTEXITCODE): $url" }
    } else {
        Invoke-WebRequest -Uri $url -OutFile $archive
    }
    $actual = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash
    if ($actual -ne $archiveSha256) {
        throw "SHA-256 mismatch for ${archiveName}:`n  expected $archiveSha256`n  actual   $actual`nThe download was not installed."
    }
    Write-Host "verified $archiveName (SHA-256 ok)"
}

$stage = Join-Path $work 'extracted'
if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
Expand-Archive -LiteralPath $archive -DestinationPath $stage

$zipLoader = Join-Path $stage 'bin\xinput1_4.dll'
$zipMods = Join-Path $stage 'mods'
if (-not (Test-Path -LiteralPath $zipLoader -PathType Leaf) -or -not (Test-Path -LiteralPath $zipMods -PathType Container)) {
    throw "unexpected archive layout in $archiveName (expected bin\xinput1_4.dll and mods\)."
}

# 1) The loader beside leowenya.exe (Vodka layout): leowenya.exe imports xinput1_4.dll, so
#    Windows loads this copy first; it forwards every call to the system DLL and loads
#    mods\ViceHook.dll, which in turn loads mods\*.asi beside it.
if ($PSCmdlet.ShouldProcess($loader, "Install Kerosene $version loader")) {
    Backup-File $loader $backupDir
    Copy-Item -LiteralPath $zipLoader -Destination $loader -Force
    Write-Host "loader -> $loader"
}

# 2) The mods folder. Shipped data files (locales, vehicle lists, ...) are overwritten;
#    files that are not in the zip (settings.ini, wear_look.ini, bookmarks, outfits,
#    ViceHook.ini, addons) are never touched.
if ($PSCmdlet.ShouldProcess($modsDir, "Install Kerosene $version mods")) {
    New-Item -ItemType Directory -Force -Path $modsDir | Out-Null
    foreach ($name in @('ViceHook.dll', 'Kerosene.asi')) {
        Backup-File (Join-Path $modsDir $name) $backupDir
    }
    Copy-Item -Path (Join-Path $zipMods '*') -Destination $modsDir -Recurse -Force
    Write-Host "mods -> $modsDir (ViceHook.dll, Kerosene.asi, Kerosene\)"
    $zipLicenses = Join-Path $stage 'licenses'
    if (Test-Path -LiteralPath $zipLicenses -PathType Container) {
        $licDest = Join-Path $modsDir 'Kerosene\licenses'
        New-Item -ItemType Directory -Force -Path $licDest | Out-Null
        Copy-Item -Path (Join-Path $zipLicenses '*') -Destination $licDest -Recurse -Force
    }
    $otherAsi = Get-ChildItem -LiteralPath $modsDir -File -Filter '*.asi' |
        Where-Object { $_.Name -ne 'Kerosene.asi' }
    foreach ($asi in $otherAsi) {
        Write-Host "note: other plugin present, left alone: $($asi.FullName)"
    }
    # 3) Hotkey preset, only when the user has no settings.ini yet. Kerosene picks its
    #    key map by exe-name prefix (vodka*/larp*/...) and falls back to the VIctory map
    #    against leowenya.exe: menu F7, clean F8, ghost F9, first person F5 — all keys the
    #    layer itself uses (F5 on-foot, F6 cursor lock, F7 first person, F8 camera
    #    auto-center, F9 perf panel, F10 settings menu). The Vodka map avoids them all.
    $settingsIni = Join-Path $modsDir 'Kerosene\settings.ini'
    if (-not (Test-Path -LiteralPath $settingsIni)) {
        $preset = @'
# Kerosene settings (preset by the leowenya installer; safe to edit while the game is closed)
# Hotkeys remapped off the layer's own keys (F5 on-foot, F6 cursor lock, F7 first person,
# F8 camera auto-center, F9 perf panel, F10 settings menu). Kerosene auto-detects the host
# by exe name and falls back to the VIctory map against leowenya.exe (menu F7, clean F8,
# ghost F9, first person F5) — every one of those collides here, hence this preset.
menu_key=F4
clean_key=F3
ghost_key=F2
noclip_key=F11
first_person_key=F12
'@
        Set-Content -LiteralPath $settingsIni -Value $preset -Encoding utf8
        Write-Host "hotkey preset -> $settingsIni (F4 menu, F3 clean recording, F2 ghost, F11 noclip, F12 first person)"
    }
}

Write-Host ""
Write-Host "Kerosene $version installed into $Destination."
Write-Host 'Start the game as usual and press F4 for the menu (controller: RB + d-pad left).'
Write-Host "Logs: $modsDir\ViceHookLoader.log and $modsDir\ViceHook.log"
Write-Host "Uninstall: .\scripts\get-kerosene.ps1 -Destination '$Destination' -Uninstall"

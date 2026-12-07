@echo off
setlocal
title Leowenya - Step 1: Select GTA VI Game Folder
set "LEOWENYA_ROOT=%~dp0"
if "%LEOWENYA_ROOT:~-1%"=="\" set "LEOWENYA_ROOT=%LEOWENYA_ROOT:~0,-1%"

echo ====================================================================
echo  STEP 1: Select the folder containing game_scarlett_master.exe
echo ====================================================================
echo.
powershell.exe -NoProfile -ExecutionPolicy Bypass -STA -Command "Add-Type -AssemblyName System.Windows.Forms; $dlg = New-Object System.Windows.Forms.FolderBrowserDialog; $dlg.Description = 'Select the GTA VI folder containing game_scarlett_master.exe'; $dlg.ShowNewFolderButton = $false; if ($dlg.ShowDialog() -eq 'OK') { $sel = $dlg.SelectedPath.TrimEnd('\'); if (Test-Path -LiteralPath (Join-Path $sel 'game_scarlett_master.exe')) { [IO.File]::WriteAllText((Join-Path $env:LEOWENYA_ROOT 'game-dir.txt'), $sel + \"`r`n\", [Text.UTF8Encoding]::new($false)); Write-Host ('OK! Saved game folder: ' + $sel) -ForegroundColor Green } else { Write-Host ('ERROR: game_scarlett_master.exe not found in: ' + $sel) -ForegroundColor Red; exit 1 } } else { Write-Host 'Cancelled.' -ForegroundColor Yellow; exit 2 }"
if errorlevel 1 (
    echo.
    echo You can also create game-dir.txt manually in this folder with the full path to the game folder.
)
echo.
pause
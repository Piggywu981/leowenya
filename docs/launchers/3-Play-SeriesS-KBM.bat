@echo off
setlocal
title GTA VI - Leowenya Series S (Keyboard + Mouse)
set "LEOWENYA_ROOT=%~dp0"
if "%LEOWENYA_ROOT:~-1%"=="\" set "LEOWENYA_ROOT=%LEOWENYA_ROOT:~0,-1%"

if not exist "%LEOWENYA_ROOT%\game-dir.txt" (
    echo ERROR: game-dir.txt not found!
    echo Please run 1-Select-Game-Folder.bat first to choose your GTA VI folder.
    pause
    exit /b 1
)

set /p "LEOWENYA_GAME_DIR="<"%LEOWENYA_ROOT%\game-dir.txt"
set "LEOWENYA_GAME_DIR=%LEOWENYA_GAME_DIR:"=%"
if "%LEOWENYA_GAME_DIR:~-1%"=="\" set "LEOWENYA_GAME_DIR=%LEOWENYA_GAME_DIR:~0,-1%"
set "LEOWENYA_GAME_EXE=%LEOWENYA_GAME_DIR%\game_scarlett_master.exe"

if not exist "%LEOWENYA_GAME_EXE%" (
    echo ERROR: game_scarlett_master.exe not found at:
    echo   %LEOWENYA_GAME_EXE%
    echo Please re-run 1-Select-Game-Folder.bat and pick the correct folder.
    pause
    exit /b 1
)

if not exist "%LEOWENYA_ROOT%\cache" mkdir "%LEOWENYA_ROOT%\cache"
if not exist "%LEOWENYA_ROOT%\data" mkdir "%LEOWENYA_ROOT%\data"
if not exist "%LEOWENYA_ROOT%\logs" mkdir "%LEOWENYA_ROOT%\logs"
if not exist "%LEOWENYA_ROOT%\mods" mkdir "%LEOWENYA_ROOT%\mods"

set "LEOWENYA_CACHE_DIR=%LEOWENYA_ROOT%\cache"
set "LEOWENYA_DATA_DIR=%LEOWENYA_ROOT%\data"
set "LEOWENYA_DLSS_PATH=%LEOWENYA_ROOT%\bin\dlss"
set "LEOWENYA_FSR_PATH=%LEOWENYA_ROOT%\bin\fsr"
set "LEOWENYA_SHADER_REPLACE=%LEOWENYA_ROOT%\bin\shader-replace"
set "LEOWENYA_CONTROLS=mnk"
set "LEOWENYA_CONTROLS_INI=%LEOWENYA_ROOT%\controls.ini"
set "LEOWENYA_PROMPTS=keys"
set "LEOWENYA_MOUSE_CAMERA=direct"
set "LEOWENYA_KEYBOARD_DRIVING=1"
set "LEOWENYA_VEHICLE_AUTO_CENTER=0"
set "LEOWENYA_DISPLAY_MODE=borderless"
set "LEOWENYA_PRELOAD_THREADS=high"

echo Starting GTA VI - Leowenya (Series S, Keyboard + Mouse)...
echo Game:     %LEOWENYA_GAME_DIR%
echo Mode:     Keyboard + Mouse (PC key prompts, direct 1:1 mouse, keyboard driving)
echo Data:     %LEOWENYA_DATA_DIR%
echo Cache:    %LEOWENYA_CACHE_DIR%
echo In-game:  F10 = Settings, F9 = Overlay, F7 = 1st-Person, Alt+Enter = Fullscreen
echo.

pushd "%LEOWENYA_ROOT%"
powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "$log = Join-Path (Join-Path $env:LEOWENYA_ROOT 'logs') ('leowenya-seriess-kbm-{0:yyyyMMdd-HHmmss}.log' -f (Get-Date)); Write-Host ('Log: ' + $log); & (Join-Path $env:LEOWENYA_ROOT 'bin\leowenya.exe') run $env:LEOWENYA_GAME_EXE --console series-s --execute 2>&1 | Tee-Object -FilePath $log; exit $LASTEXITCODE"
set "RC=%ERRORLEVEL%"
popd
if not "%RC%"=="0" pause
exit /b %RC%
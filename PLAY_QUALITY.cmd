@echo off
REM leowenya - tuned for the Core Ultra 9 275HX + RTX 5070 Laptop 8 GB.
REM Series S + DLSS Quality (1280x720 inside -> 1080p), all optimizations, keyboard/mouse/controller together.
REM Double-click = coexist mode (keyboard + mouse + Xbox/PC pad at once).
REM   PLAY_QUALITY.cmd native      - 1:1 native mouse + Sony/generic pad
REM   PLAY_QUALITY.cmd gamepadlog  - log which XInput path answers per slot
REM   PLAY_QUALITY.cmd preview     - print the exact victory arguments, do not start
REM The fastest picture is PLAY_ALL_INPUTS.cmd (DLSS performance, 960x540).
setlocal
set "PSH=powershell"
where pwsh >nul 2>&1 && set "PSH=pwsh"
set "MODE=coexist"
set "EXTRA="
if /I "%~1"=="native" set "MODE=native"
if /I "%~1"=="gamepadlog" set "EXTRA=-GamepadLog"
if /I "%~1"=="preview" set "EXTRA=-PreviewOnly"
"%PSH%" -NoProfile -ExecutionPolicy Bypass -File "%~dp0tools\launch-quality-inputs.ps1" -InputMode %MODE% %EXTRA%
endlocal
pause

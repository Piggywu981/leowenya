@echo off
REM leowenya - tuned for the Core Ultra 9 275HX + RTX 5070 Laptop 8 GB.
REM Foxhound picture (Series X / 1440p / DLSS Quality) + all optimizations + keyboard/mouse/controller.
REM Double-click = coexist mode (keyboard + mouse + Xbox/PC pad at once).
REM   PLAY_FOXHOUND_INPUTS.cmd native      - 1:1 native mouse + Sony/generic pad
REM   PLAY_FOXHOUND_INPUTS.cmd gamepadlog  - log which XInput path answers per slot
REM   PLAY_FOXHOUND_INPUTS.cmd preview     - print the exact victory arguments, do not start
setlocal
set "PSH=powershell"
where pwsh >nul 2>&1 && set "PSH=pwsh"
set "MODE=coexist"
set "EXTRA="
if /I "%~1"=="native" set "MODE=native"
if /I "%~1"=="gamepadlog" set "EXTRA=-GamepadLog"
if /I "%~1"=="preview" set "EXTRA=-PreviewOnly"
"%PSH%" -NoProfile -ExecutionPolicy Bypass -File "%~dp0tools\launch-foxhound-inputs.ps1" -InputMode %MODE% %EXTRA%
endlocal
pause

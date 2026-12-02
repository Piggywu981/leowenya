@echo off
rem leowenya - tuned for the Core Ultra 9 275HX + RTX 5070 Laptop 8 GB.
rem One-click GTA VI: all optimizations on, keyboard + mouse + controller at the same time.
rem   PLAY_ALL_INPUTS.cmd                     coexist mode (Xbox/PC pad + keys + mouse)
rem   PLAY_ALL_INPUTS.cmd preview             print the argument list, do not start
rem   PLAY_ALL_INPUTS.cmd native              native 1:1 mouse + DualSense/generic pad
rem   PLAY_ALL_INPUTS.cmd native gamepadlog   also log which pad answers each slot
setlocal EnableDelayedExpansion
set "PS1=%~dp0tools\launch-all-inputs.ps1"
set "PSH=powershell"
where pwsh >nul 2>nul && set "PSH=pwsh"
if not exist "%PS1%" (
  echo Not found: %PS1%
  pause
  exit /b 1
)
set "PSARGS="
:collect
if "%~1"=="" goto :run
if /i "%~1"=="preview" set "PSARGS=!PSARGS! -PreviewOnly"
if /i "%~1"=="native" set "PSARGS=!PSARGS! -InputMode native"
if /i "%~1"=="gamepadlog" set "PSARGS=!PSARGS! -GamepadLog"
shift
goto :collect
:run
echo Starting GTA VI with all optimizations + keyboard/mouse/controller...
%PSH% -NoProfile -ExecutionPolicy Bypass -File "%PS1%" %PSARGS%
echo.
echo Game process launched. Close this window any time; the game keeps running.
pause

@echo off
rem leowenya - one-click: Series X (2560x1440 scene), DLSS balanced, Hydra level of detail.
rem   PLAY_LOD_SERIESX.cmd             start
rem   PLAY_LOD_SERIESX.cmd preview     print the argument list, do not start
rem   PLAY_LOD_SERIESX.cmd native      native 1:1 mouse instead of the coexist mapping
rem   PLAY_LOD_SERIESX.cmd gamepadlog  also log which pad answers each slot
setlocal EnableDelayedExpansion
set "PS1=%~dp0tools\launch-all-inputs.ps1"
set "PSH=powershell"
where pwsh >nul 2>nul && set "PSH=pwsh"
if not exist "%PS1%" (
  echo Not found: %PS1%
  pause
  exit /b 1
)
set "PSARGS=-Console series-x -Dlss balanced -Res 1440 -Detail hydra"
:collect
if "%~1"=="" goto :run
if /i "%~1"=="preview" set "PSARGS=!PSARGS! -PreviewOnly"
if /i "%~1"=="native" set "PSARGS=!PSARGS! -InputMode native"
if /i "%~1"=="gamepadlog" set "PSARGS=!PSARGS! -GamepadLog"
shift
goto :collect
:run
echo Starting GTA VI: Series X 1440p, DLSS balanced, Hydra level of detail...
%PSH% -NoProfile -ExecutionPolicy Bypass -File "%PS1%" %PSARGS%
echo.
echo Game process launched. Close this window any time; the game keeps running.
pause

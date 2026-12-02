@echo off
rem One-click GTA VI on leowenya (Core Ultra 9 275HX + RTX 5070 Laptop 8 GB) with the validated 8GB high-fps profile.
rem   PLAY_8GB.cmd          start the game (cached shaders, fast after first run)
rem   PLAY_8GB.cmd preview  only print the argument list, do not start
setlocal
set "PS1=%~dp0tools\launch-highfps-8gb.ps1"
set "GAME=G:\Leonida\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe"
set "PSH=powershell"
where pwsh >nul 2>nul && set "PSH=pwsh"
if not exist "%PS1%" (
  echo Not found: %PS1%
  pause
  exit /b 1
)
if not exist "%GAME%" (
  echo Not found: %GAME%
  pause
  exit /b 1
)
if /i not "%~1"=="preview" goto :run
%PSH% -NoProfile -ExecutionPolicy Bypass -File "%PS1%" -GameExe "%GAME%" -PreviewOnly
pause
exit /b %errorlevel%
:run
echo Starting GTA VI with the 8GB profile (Series S + DLSS Performance + Frame Gen 2)...
%PSH% -NoProfile -ExecutionPolicy Bypass -File "%PS1%" -GameExe "%GAME%"
echo.
echo Game process launched. Close this window any time; the game keeps running.
pause

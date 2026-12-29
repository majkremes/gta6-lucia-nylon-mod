@echo off
rem Starts files\setup.ps1, which you can read in Notepad. It needs no administrator rights.
setlocal DisableDelayedExpansion
title Lucia Nylon: Uninstall
set "PS=%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe"
if not exist "%~dp0files\setup.ps1" goto zip
if not exist "%PS%" goto fail
"%PS%" -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0files\setup.ps1" uninstall
set "R=%errorlevel%"
if "%R%"=="10" exit /b 0
if "%R%"=="11" exit /b 0
if "%R%"=="12" exit /b 1
:fail
echo.
echo   Windows PowerShell could not run the installer on this PC.
echo   You can install by hand: README.txt says how. It is two things to copy.
echo.
pause
exit /b 1
:zip
echo.
echo   Extract the whole zip first: right-click it and choose Extract All.
echo   Then run Uninstall.bat from the extracted folder.
echo.
pause
exit /b 1

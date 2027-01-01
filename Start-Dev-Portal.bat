@echo off
setlocal EnableExtensions DisableDelayedExpansion
cd /d "%~dp0" || exit /b 1
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where pwsh.exe >nul 2>nul || (
    echo PowerShell 7 is required to open the developer portal.
    pause
    exit /b 1
)
pwsh.exe -NoProfile -STA -File "%~dp0tools\dev-portal.ps1"
if errorlevel 1 pause

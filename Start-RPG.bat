@echo off
setlocal EnableExtensions DisableDelayedExpansion
cd /d "%~dp0" || exit /b 1
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
echo RPG - optimerad version. Tryck F1 i spelet for FPS och GPU-tid.
echo Forsta bygget kan ta flera minuter.
if /i "%~1"=="--build-only" (
    cargo build --release --locked -p game_app
    if errorlevel 1 exit /b 1
    exit /b 0
)
cargo run --release --locked -p game_app
if not errorlevel 1 exit /b 0
echo Spelet kunde inte byggas eller startas. Se felet ovan.
pause
exit /b 1

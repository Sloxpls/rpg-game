@echo off
setlocal
cd /d "%~dp0" || goto fail
set "before="
for /f %%H in ('git rev-parse HEAD') do set "before=%%H"
if not defined before goto fail
call "%~dp0pull.bat" --called
if errorlevel 1 goto fail
set "after="
for /f %%H in ('git rev-parse HEAD') do set "after=%%H"
if not "%before%"=="%after%" (
    echo Nya commits hamtades. Granska och testa andringarna innan du kor push.bat igen.
    goto fail
)
git push origin master || goto fail
echo Push klar.
pause
exit /b 0

:fail
echo Ingen bekraftad push. Kontrollera meddelandet ovan.
pause
exit /b 1

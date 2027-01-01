@echo off
setlocal
cd /d "%~dp0" || goto fail
git rev-parse --show-toplevel || goto fail
git status --short --branch || goto fail
set "branch="
for /f %%B in ('git branch --show-current') do set "branch=%%B"
if not "%branch%"=="master" (
    echo Byt till master innan du fortsatter.
    goto fail
)
for /f "delims=" %%S in ('git status --porcelain') do (
    echo Det finns lokala andringar. Granska och committa dem manuellt forst.
    goto fail
)
git pull --rebase --no-autostash origin master || goto fail
echo Pull klar.
if /i not "%~1"=="--called" pause
exit /b 0

:fail
echo Stopp. Kontrollera meddelandet ovan och git status.
if /i not "%~1"=="--called" pause
exit /b 1

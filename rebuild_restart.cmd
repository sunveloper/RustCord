@echo off
rem Build the installer, install it over the running RustCord and start it again.
setlocal
set "SCRIPT=%~dp0scripts\rebuild_restart.ps1"
set "REBUILD_MARK=%TEMP%\rebuild_restart_%RANDOM%%RANDOM%.mark"
where /q pwsh || goto ps5
call pwsh -NoProfile -ExecutionPolicy Bypass -File "%SCRIPT%"
set "RC=%ERRORLEVEL%"
if "%RC%"=="0" goto done
rem The marker means the steps were reached: keep their exit code.
if exist "%REBUILD_MARK%" goto done
echo pwsh failed, exit %RC%: using powershell
:ps5
rem powershell 5 must not inherit pwsh 7's module path.
set "PSModulePath="
powershell -NoProfile -ExecutionPolicy Bypass -File "%SCRIPT%"
set "RC=%ERRORLEVEL%"
:done
if exist "%REBUILD_MARK%" del "%REBUILD_MARK%"
exit /b %RC%

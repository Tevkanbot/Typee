@echo off
setlocal
rem Let Windows PowerShell discover its own modules when launched from pwsh.
set "PSModulePath="
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\download-portable.ps1" %*
exit /b %ERRORLEVEL%

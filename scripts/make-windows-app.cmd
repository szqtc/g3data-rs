@echo off
rem ---------------------------------------------------------------------------
rem Launcher for make-windows-app.ps1 that works under the default Windows
rem execution policy.
rem
rem A stock Windows client ships with the PowerShell execution policy set to
rem "Restricted", which refuses to load ANY .ps1 file -- no matter whether it
rem carries a Mark-of-the-Web. The usual symptom is:
rem
rem     .\scripts\make-windows-app.ps1 : cannot be loaded because running
rem     scripts is disabled on this system
rem
rem -ExecutionPolicy Bypass applies to this one process only; it is not a
rem permanent settings change and needs no administrator rights. Arguments are
rem passed straight through, so every switch of the .ps1 works here too:
rem
rem     scripts\make-windows-app.cmd
rem     scripts\make-windows-app.cmd -NoBuild
rem     scripts\make-windows-app.cmd -NoZip -Offline
rem     scripts\make-windows-app.cmd -Features gpui-fast
rem ---------------------------------------------------------------------------
setlocal
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0make-windows-app.ps1" %*
exit /b %ERRORLEVEL%

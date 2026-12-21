@echo off
rem Installs Atoll for this user. Double-click it; run it again to update.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0install.ps1"
pause

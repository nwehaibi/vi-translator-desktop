@echo off
rem VI Translator, the experimental build on a data folder of its own (see isolated-test.ps1 and FORK.md).
rem Double-click: the everyday data is checked, copied once, and left as it is.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0isolated-test.ps1" %*
if errorlevel 1 pause

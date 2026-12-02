@echo off
rem Place this file on the PATH. Do not use setlocal here:
rem the cd must persist after the batch file ends.
rem The binary is resolved next to this file; the PATH is only a fallback.
set "PN_EXE=%~dp0pin-navigator-bin.exe"
if not exist "%PN_EXE%" for %%I in (pin-navigator-bin.exe) do set "PN_EXE=%%~$PATH:I"
if not defined PN_EXE (
    echo pin-navigator: cannot find pin-navigator-bin.exe next to this file or on the PATH 1>&2
    exit /b 1
)
set "PN_TMP=%TEMP%\pin-navigator-%RANDOM%%RANDOM%.txt"
set "PN_DIR="
"%PN_EXE%" --out "%PN_TMP%" %*
if exist "%PN_TMP%" set /p PN_DIR=<"%PN_TMP%"
if exist "%PN_TMP%" del "%PN_TMP%"
if defined PN_DIR cd /d "%PN_DIR%"
set "PN_EXE="
set "PN_TMP="
set "PN_DIR="
exit /b 0

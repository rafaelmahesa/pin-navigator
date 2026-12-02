@echo off
rem Place this file in a folder on the PATH. Do not use setlocal here:
rem the cd must persist after the batch file ends.
set "PN_TMP=%TEMP%\pin-navigator-%RANDOM%%RANDOM%.txt"
set "PN_DIR="
pin-navigator-bin --out "%PN_TMP%"
if exist "%PN_TMP%" set /p PN_DIR=<"%PN_TMP%"
if exist "%PN_TMP%" del "%PN_TMP%"
if defined PN_DIR cd /d "%PN_DIR%"
set "PN_TMP="
set "PN_DIR="

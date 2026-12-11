@echo off
setlocal
cd /d "%~dp0"

py -3 --version >nul 2>nul
if not errorlevel 1 (
    set "PYTHON=py -3"
    goto upgrade
)

python --version >nul 2>nul
if not errorlevel 1 (
    set "PYTHON=python"
    goto upgrade
)

echo Python 3 was not found. Install Python 3.10 or newer first.
pause
exit /b 1

:upgrade
%PYTHON% -m pip install --upgrade "pypresence>=4.5.1,<5"
if errorlevel 1 (
    echo Could not update pypresence. Check your internet connection.
    pause
    exit /b 1
)
echo Discord RPC library updated successfully.
pause
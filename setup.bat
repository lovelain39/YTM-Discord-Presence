@echo off
setlocal
cd /d "%~dp0"

echo YouTube Music - Discord Presence setup
echo Create a Discord application at https://discord.com/developers/applications
echo Then copy its Application ID from General Information.
set /p "CLIENT_ID=Enter your Discord Application ID: "
if not defined CLIENT_ID (
    echo Application ID is required.
    pause
    exit /b 1
)

echo(%CLIENT_ID%| findstr /r /x "[0-9][0-9]*" >nul
if errorlevel 1 (
    echo Invalid Application ID. Use digits only.
    pause
    exit /b 1
)

>config.json echo {"client_id":"%CLIENT_ID%"}

py -3 --version >nul 2>nul
if not errorlevel 1 (
    set "PYTHON=py -3"
    goto install_dependencies
)

python --version >nul 2>nul
if not errorlevel 1 (
    set "PYTHON=python"
    goto install_dependencies
)

echo Python 3 was not found. Install Python 3.10 or newer, then run setup.bat again.
start "" "https://www.python.org/downloads/"
pause
exit /b 1

:install_dependencies
%PYTHON% -m pip install --upgrade -r requirements.txt
if errorlevel 1 (
    echo Could not install dependencies. Check Python and your internet connection.
    pause
    exit /b 1
)

echo.
echo In Chrome, enable Developer mode and choose Load unpacked.
echo Select this extension folder: %CD%\chrome-extension
start "" "chrome://extensions/"
explorer.exe "%CD%\chrome-extension"
echo After loading the extension, leave Discord open and start start_tray.vbs.
pause

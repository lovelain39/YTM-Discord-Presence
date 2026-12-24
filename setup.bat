@echo off
setlocal
cd /d "%~dp0"
if not exist ytm-presence.exe (
    echo Building from source. This step requires Rust and Windows build tools.
    cargo build --release --locked || goto failed
    copy /y target\release\ytm-presence.exe . >nul || goto failed
)
echo Close the old companion before starting this version.
echo Application ID: https://discord.com/developers/applications
powershell.exe -NoProfile -Command "$ErrorActionPreference='Stop'; $dir=Join-Path $env:LOCALAPPDATA 'YTM-Presence'; $cfg=Join-Path $dir 'config.json'; [void][IO.Directory]::CreateDirectory($dir); $id=Read-Host 'Application ID (Enter to keep existing settings)'; if ($id) { if ($id -notmatch '^[0-9]{17,20}$') {throw 'Expected 17-20 digits'}; @{client_id=$id} | ConvertTo-Json | Set-Content -Encoding ASCII -LiteralPath $cfg } elseif (!(Test-Path -LiteralPath $cfg)) {throw 'Application ID required'}"
if errorlevel 1 goto failed
choice /m "Start YTM Presence automatically at Windows sign-in"
if errorlevel 2 goto launch
powershell.exe -NoProfile -Command "$ErrorActionPreference='Stop'; $shell=New-Object -ComObject WScript.Shell; $link=$shell.CreateShortcut((Join-Path ([Environment]::GetFolderPath('Startup')) 'YTM Presence (Rust).lnk')); $link.TargetPath=(Resolve-Path .\ytm-presence.exe).Path; $link.WorkingDirectory=$PWD.Path; $link.Save()"
if errorlevel 1 goto failed
:launch
start "" "%~dp0ytm-presence.exe"
echo If needed, load the chrome-extension folder at chrome://extensions/
pause
exit /b 0
:failed
echo Setup failed.
pause
exit /b 1

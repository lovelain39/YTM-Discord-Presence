# YouTube Music Discord Presence

Show the track, artist, cover art, and playback progress from YouTube Music on your Discord profile. A Chrome extension reads the player, and a Rust companion runs in the Windows system tray. Neither component records audio.

<img src="panel.png" alt="The tray panel showing a track and the Discord connection status" width="237">

## Set up on Windows 10 or 11

1. Download **YTM-Presence-Windows-x64** from a successful GitHub Actions run. Extract the ZIP to a folder you plan to keep. The prebuilt app runs without Python or Rust.
2. If you're upgrading, exit the previous companion from the system tray. If you used the Python version, remove its shortcut from `shell:startup`.
3. Run `setup.bat`. Press Enter to keep your existing settings, or enter your Discord **Application ID**. To get one, open the [Discord Developer Portal](https://discord.com/developers/applications), select **New Application**, and copy **Application ID** from **General Information**. You only need the ID. Keep your bot token and client secret private.
4. Choose `Y` to start the companion when you sign in to Windows. To disable automatic startup later, press **Win+R**, enter `shell:startup`, and delete the **YTM Presence (Rust)** shortcut.
5. In Chrome, open `chrome://extensions/`, enable **Developer mode**, click **Load unpacked**, and select the `chrome-extension` folder. If you already loaded this folder, click **Reload** on the extension instead. Refresh your [YouTube Music](https://music.youtube.com/) tab and play a track.

For future launches, run `ytm-presence.exe`. Settings are stored in `%LOCALAPPDATA%\YTM-Presence\config.json`. If an older version stored `config.json` next to the executable, move it to the new location or enter your ID again in `setup.bat`. Keep personal settings out of the repository.

## Tray controls

- **Left-click** the tray icon to see the current track and connection status. When no track is loaded, the panel shows only the Discord controls.
- Turn off **Show on Discord** to hide your music until you turn it back on or restart the companion.
- Pausing keeps the track in the panel and removes it from your Discord profile.
- Click outside the panel, press **Esc**, or use the close button to hide the panel. The companion keeps running. To quit, right-click the tray icon and select **Exit**.

The panel uses [Nunito](https://github.com/googlefonts/nunito) SemiBold and Bold, bundled under the [SIL Open Font License](fonts/LICENSE.txt). Background blur depends on your Windows version and **Settings → Personalization → Colors → Transparency effects**.

## Connection and privacy

The companion listens on `127.0.0.1:8765/track` and keeps the latest update in memory. It checks for Discord every three seconds and reconnects automatically after Discord starts or restarts. If the browser stops sending updates for 15 seconds, the companion clears your Discord activity.

Cover art loads directly from YouTube or Google image servers and stays in memory. If the extension doesn't supply artwork, the companion tries the video thumbnail from the YouTube Music link. A music note appears while the image loads or if it's unavailable.

If the panel stays on **Connecting…**, check your Application ID and sign in to the Discord desktop app. Discord in a browser doesn't support this connection. If the panel says **Connected** but your track is missing, check **Show on Discord** and Discord's activity privacy settings.

## Build from source

Install [stable Rust](https://rustup.rs/) for Windows x64 and Visual Studio Build Tools with **Desktop development with C++** and the Windows SDK. Run these commands in PowerShell from the project root:

```powershell
cargo test --locked
cargo build --release --locked
Copy-Item target\release\ytm-presence.exe . -Force
.\setup.bat
```

Tests use a separate local HTTP port and a test Windows named pipe. They run without Discord. The Chrome extension uses JavaScript and Manifest V3.

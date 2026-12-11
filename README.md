# YouTube Music Discord Presence

Show the track playing in YouTube Music on your Discord profile. This project has two parts: a Chrome extension that reads the current track and a small Windows tray companion that sends it to the Discord desktop app. It does not record or download audio.

## Before you start

You need:

- Windows 10 or 11
- Google Chrome
- The Discord desktop app, signed in and running
- Python 3.10 or newer
- An internet connection for the first setup

## Install and set it up

### 1. Download the project from GitHub

On the GitHub project page, click **Code → Download ZIP**. Extract the downloaded ZIP to a regular folder, for example `Documents\YTM Discord Presence`. Keep the folder there after setup.

Do not use the Chrome Web Store upload ZIP if one is linked separately. That ZIP contains only the browser extension; the GitHub project ZIP contains the Windows companion too.

### 2. Install Python

If Python 3.10 or newer is not installed, download it from [python.org](https://www.python.org/downloads/). During installation, enable **Add Python to PATH**.

### 3. Create a Discord Application ID

Each user needs an Application ID for Discord Rich Presence:

1. Open the [Discord Developer Portal](https://discord.com/developers/applications) and choose **New Application**.
2. Give your Discord app any recognizable name. The activity label sent by this program is `Youtube Music`.
3. Open **General Information** and copy **Application ID**.

You do not need to create a bot, invite a bot to a server, or copy a bot token or Client Secret. Only use the Application ID.

### 4. Run the setup file

Double-click `setup.bat` in the extracted project folder. Paste the Application ID when prompted and press Enter. The setup installs or updates the required Python library, saves your ID in a local `config.json`, opens Chrome's extensions page, and opens the extension folder.

`config.json` is created on your computer and should not be shared or uploaded to GitHub.

### 5. Add the extension to Chrome

1. On `chrome://extensions`, turn on **Developer mode**.
2. Click **Load unpacked**.
3. Select the `chrome-extension` folder inside the extracted project.

Select the `chrome-extension` folder itself. Do not select the project root. Confirm that **YouTube Music Discord Presence** is enabled.

### 6. Start listening

1. Keep the Discord desktop app open.
2. Open [YouTube Music](https://music.youtube.com) in Chrome and play a track.
3. Double-click `start_tray.vbs` in the project folder.

The companion runs without a console window. Its icon appears in the Windows notification area near the clock. If you do not see it, click the `^` arrow to show hidden icons.

## Use the tray icon

- Left-click the icon to turn Discord status on or off.
- Right-click it to open the menu or exit the companion.
- Click the Chrome extension toolbar icon while on YouTube Music to request a fresh track update.
- When playback is paused, the activity card is hidden. It returns when playback resumes.

Run only one companion at a time. Do not start `start_tray.vbs` and `start_presence.bat` together.

## Optional: start with Windows

1. Press `Win + R`, type `shell:startup`, and press Enter.
2. Create a shortcut in the folder that opens. Set its target to `start_tray.vbs` in the extracted project folder.
3. Keep the project folder in the same location. If you move it, update the shortcut.

## Privacy and data

The extension reads the current YouTube Music track title, artist, album, cover image URL, playback state, and timing. It sends this information to the companion on the same computer (`127.0.0.1`). The companion sends Rich Presence to the running Discord desktop app. The project does not send track data to a project server and does not capture audio. Discord may show your activity according to your Discord activity privacy settings.

## Troubleshooting

- **Discord Phoenix reports that Discord was not found:** use the latest project files. The companion now tries the numbered Windows RPC pipes directly (`discord-ipc-0` through `discord-ipc-9`) as a fallback. Make sure the desktop client is fully open and signed in, then restart `start_tray.vbs`.
- **Discord Phoenix or the new desktop client does not show the activity:** run `update_dependencies.bat` to update pypresence to 4.5.1 or newer without changing your saved configuration. Then fully exit Discord and the tray companion, reopen Discord, and start `start_tray.vbs`.
- **The activity stops after Discord restarts:** the tray companion retries the local RPC connection automatically. If it stays offline, toggle the tray icon off and on once.
- **The setup says Python was not found:** install Python 3.10+ and enable **Add Python to PATH**, then run `setup.bat` again.
- **Chrome cannot load the extension:** choose the `chrome-extension` subfolder, not the project root. The selected folder must contain `manifest.json`.
- **Nothing appears in Discord:** make sure the Discord desktop app is running, the Chrome extension is enabled, a track is playing, and the tray companion is running and enabled.
- **The tray icon is missing:** click the `^` arrow by the Windows clock to show hidden icons.
- **The app fails to start:** exit any other running copy from its tray menu, then run `start_tray.vbs` again.
- **The cover is missing:** Discord may not display the external artwork URL. Track title and artist can still appear.

## Uninstall

Right-click the tray icon and choose **Exit**. Then open `chrome://extensions`, remove **YouTube Music Discord Presence**, and delete the extracted project folder if you no longer need it. You can also remove the Discord application you created in the Developer Portal, if desired.

## License

See [LICENSE](LICENSE).



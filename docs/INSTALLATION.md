# Installation

**Requirements:** Windows 10/11 x64 and the WebView2 runtime (part of Windows 11; the installer downloads it when missing). FFmpeg is optional, see [API_SETUP.md](API_SETUP.md).

| File | Installs for | Admin rights |
|---|---|---|
| `MediaBot-Setup.exe` (recommended) | current user, `%LOCALAPPDATA%\MediaBot` | no |
| `MediaBot-Portable.zip` (not published yet) | nobody; runs from any writable folder | no |
| `MediaBot-Setup.msi` | all users, Program Files | yes |

The installers are **not code-signed**, so Windows SmartScreen may warn about an unknown publisher.
Silent installation: `MediaBot-Setup.exe /S`. Use one of the two installers, not both.

**Portable:** unpack the zip and start `mediabot.exe`. Settings and history are kept in the `data` folder beside it, because of the `portable.txt` file. Keys stay in Windows Credential Manager, so enter them once per computer. To update, replace `mediabot.exe`. WebView2 must be present (it is part of Windows 11).

Uninstall from Windows Settings → Apps. Settings and history stay in `%APPDATA%\app.mediabot.desktop`; delete that folder to remove them, and remove stored keys in Windows Credential Manager.

## Build from source
Needs Node 24, Rust (MSVC toolchain) and the Visual Studio C++ build tools.
```
npm install
npx tauri dev      # run with live reload
npx tauri build    # installers in target/release/bundle
```

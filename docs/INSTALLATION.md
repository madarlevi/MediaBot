# Installation

FFmpeg is optional everywhere, see [API_SETUP.md](API_SETUP.md).

## Windows 10/11 x64
| File | Installs for | Admin rights |
|---|---|---|
| `MediaBot-Setup.exe` (recommended) | current user, `%LOCALAPPDATA%\MediaBot` | no |
| `MediaBot-Setup.msi` | all users, Program Files | yes |
| `MediaBot-Portable.zip` | nobody; runs from any writable folder | no |

Nothing else is needed. The files are **not code-signed**, so Windows SmartScreen may warn about an unknown publisher.
Silent installation: `MediaBot-Setup.exe /S`. Use one of the two installers, not both. Installing over version 1 updates it and keeps settings, history and keys.

**Portable:** unpack the zip and start `mediabot.exe`. Settings and history are kept in the `data` folder beside it, because of the `portable.txt` file. Keys stay in Windows Credential Manager, so enter them once per computer. To update, replace `mediabot.exe`.

Uninstall from Windows Settings → Apps. Settings and history stay in `%APPDATA%\app.mediabot.desktop`; delete that folder to remove them, and remove stored keys in Windows Credential Manager.

## Linux x86_64 (glibc 2.35 or newer)
| System | Command |
|---|---|
| Debian 12+, Ubuntu 22.04+, Mint 21+ | `sudo apt install ./mediabot_*_amd64.deb` |
| Fedora | `sudo dnf install ./mediabot-*.x86_64.rpm` |
| openSUSE | `sudo zypper install --allow-unsigned-rpm ./mediabot-*.x86_64.rpm` |
| Arch | `sudo pacman -U mediabot-*.pkg.tar.zst` |
| Any, without installing | `chmod +x MediaBot-*.AppImage`, then start it; or unpack the `.tar.gz` and start `mediabot` |

Works on X11 and Wayland. Settings and history are in `~/.local/share/mediabot`. Storing keys needs a running keyring (GNOME Keyring or KWallet), and the file dialogs need `xdg-desktop-portal` and libdbus; common desktops have all of them. The packages ask for libdbus themselves, the AppImage and the tar.gz cannot.

## Build from source
Needs Rust and a C compiler (Windows: the Visual Studio C++ build tools).
```
cargo run -p mediabot-desktop                 # run
cargo build --release -p mediabot-desktop     # target/release/mediabot
bash packaging/windows/build.sh release       # installers; needs NSIS 3 and WiX 3.14
bash packaging/linux/build.sh release         # packages; downloads nfpm and appimagetool
```

# OnTheSpot Desktop: macOS build

This folder wraps the OnTheSpot server and Web UI in a native macOS app made
with [Tauri v2](https://tauri.app). Everything outside this folder is the
upstream code, plus the small YouTube Music patch described in the
[top-level README](../README.md).

## How it works

- The Tauri app starts the bundled Python server as a child process on
  `127.0.0.1:6768`. The upstream Docker image uses `6767`, so both can run at
  the same time.
- A loading screen shows until the server answers and the free media accounts
  are ready. Then the window loads the Web UI from the server.
- The server runs in its own process group. Quitting the app (⌘Q, closing the
  window, or a crash) stops every Python process. The server also watches its
  parent process and exits if the app disappears.
- Links that open a new tab go to your default browser.

## What is inside the app

| Component | Version | Source | License |
|---|---|---|---|
| Python (python-build-standalone) | 3.12 | installed with `uv python install 3.12` | PSF and others |
| Python dependencies | from `api/uv.lock` | PyPI | various |
| ffmpeg and ffprobe (static, arm64) | 9.1 | <https://ffmpeg.martin-riedl.de> | GPL |
| deno (used by yt-dlp for YouTube) | 2.9.9 | <https://github.com/denoland/deno/releases> | MIT |
| yt-dlp | the version in `api/uv.lock` | PyPI | Unlicense |

`build-server.sh` checks the sha256 of every download. The ffmpeg source code
is available from the ffmpeg build page above and from <https://ffmpeg.org>.

## Where the app keeps data

| What | Path |
|---|---|
| Config, encrypted account store, cache | `~/Library/Application Support/local.onthespot.desktop/` |
| Server log | `~/Library/Application Support/local.onthespot.desktop/server.log` |
| Updated yt-dlp | `~/Library/Application Support/local.onthespot.desktop/pylib/` |
| Audio downloads (default) | `~/Music/OnTheSpot` |
| Video downloads (default) | `~/Movies/OnTheSpot` |

On first launch the app writes the default config, the settings from
`server/ajustes-hifi.json` (MP3 320 kbps at 44.1 kHz, embedded cover plus
`cover.jpg`, `Artist - Album (Year) [MP3 320]/NN - Title` folders), and the
download folders above.

## App menu

The menu labels are in Spanish for now.

- **Abrir carpeta de descargas** (Open Downloads Folder, ⌘⇧D)
- **Actualizar yt-dlp** (Update yt-dlp): installs the latest nightly yt-dlp
  into `pylib` and restarts the server. If downloads are running, the app asks
  first.
- **Volver al yt-dlp incluido** (Revert to Bundled yt-dlp): deletes `pylib`
  and restarts the server with the yt-dlp that ships inside the app.
- **Ver registro** (View Log, ⌘L): opens `server.log` in Console.

## Build

Requirements: an Apple Silicon Mac, Xcode Command Line Tools,
[uv](https://docs.astral.sh/uv/), Node.js with npm, and Rust
(`brew install rustup`, then `rustup default stable`).

```bash
cd desktop
./build-app.sh
```

The script builds the Web UI, assembles the server in `build/server`, builds
the Tauri app, and writes:

- `dist/OnTheSpot.app`
- `dist/OnTheSpot.dmg`

By default the app gets an ad hoc signature. macOS then blocks it when it
comes from a download. To open it, right-click the app, choose **Open**, and
confirm. On recent macOS versions, use **System Settings → Privacy &
Security → Open Anyway**.

### Developer ID signing and notarization (optional)

```bash
xcrun notarytool store-credentials <profile> --team-id <TEAMID>
SIGN_IDENTITY="<Developer ID Application identity or hash>" \
NOTARY_PROFILE=<profile> ./build-app.sh
```

With `SIGN_IDENTITY`, the script signs every binary with the hardened runtime
and `entitlements.plist` (JIT for deno and Python). With `NOTARY_PROFILE`, it
also notarizes the dmg and staples the ticket to the dmg and the app.

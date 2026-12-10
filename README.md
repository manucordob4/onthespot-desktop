# OnTheSpot Desktop

> [!IMPORTANT]
> **This is an unofficial fork.** It is not made, reviewed, or supported by
> the OnTheSpot maintainers. For the official project, releases, and support,
> go to [ots-downloader/onthespot](https://github.com/ots-downloader/onthespot).
> Please do not report problems with this fork upstream.

OnTheSpot Desktop packages [OnTheSpot](https://github.com/ots-downloader/onthespot)
v2.0.5 as a self-contained native app for **macOS on Apple Silicon**.

## Why this fork exists

OnTheSpot v2 is a web application: a FastAPI server that also serves the Web
UI. Upstream runs it with Docker or with a local Python setup, and you open it
in a browser. This fork exists to run it as a normal Mac app instead:

- **No Docker, Python, ffmpeg, or deno to install.** The app contains its own
  Python 3.12, all Python dependencies, ffmpeg 9.1, and deno.
- **One window, one process tree.** The app starts the server on
  `127.0.0.1:6768` and stops it when you quit, so no server is left running in
  the background.
- **yt-dlp updates without a rebuild.** YouTube changes often. The app menu
  installs the latest yt-dlp, and can go back to the bundled version.
- **YouTube Music fixes** that the author needed for MP3 libraries (see below).

It is a personal project, published so that the source is available under the
GPL. It is not meant to compete with or replace upstream.

## What is different from upstream

Base: upstream tag `v2.0.5` (commit `bfc012a`).

1. **`desktop/` (new).** The Tauri v2 shell, the scripts that build the
   self-contained server, and the app's first-run settings. See
   [desktop/README.md](desktop/README.md) for details and build steps.
2. **YouTube Music patch** (small changes in `api/src/onthespot/`):
   - Use the real track artist and title from YouTube Music, not the channel
     name.
   - Treat `OLAK5uy_` playlists as albums, with track total and disc number
     in the tags.
   - Prefer the original AAC (m4a) stream, and let yt-dlp choose its default
     player clients.
   - Fix a type mismatch that re-encoded every file even at the target
     bitrate.
   - Crop the 16:9 YouTube thumbnail to the square cover in the middle, and
     save it as a baseline JPEG (quality 95).
   - Write ID3v2.3 tags, which more players can read.
   - Update yt-dlp to 2026.12.6 and yt-dlp-ejs to 0.9.0 in `api/uv.lock`.

Nothing else in upstream code changes. This fork does not touch Spotify
support. Spotify downloads currently fail upstream with "Audio key error"
([ots-downloader/onthespot#423](https://github.com/ots-downloader/onthespot/issues/423)),
and they fail the same way here.

## Install

Requirements: macOS 12 Monterey or later on Apple Silicon (arm64). Intel Macs
are not supported.

1. Download `OnTheSpot.dmg` from the
   [latest release](https://github.com/manucordob4/onthespot-desktop/releases/latest).
2. Open the dmg and drag **OnTheSpot** to **Applications**.
3. Open the app. The first launch takes a few seconds while the server starts.

The app is signed with a Developer ID and notarized by Apple, so macOS opens
it without a Gatekeeper warning.

To build the app yourself, see [desktop/README.md](desktop/README.md).

## License

Same as upstream: [GPL-2.0](LICENSE). The app also contains third-party
binaries under their own licenses (ffmpeg is GPL, deno is MIT, Python is under
the PSF license). [desktop/README.md](desktop/README.md) lists each one with
its source.

All credit for OnTheSpot goes to its
[authors and contributors](https://github.com/ots-downloader/onthespot/graphs/contributors).

---

## Upstream README

The text below is the upstream README for v2.0.5, unchanged. Its Docker
instructions, links, and support channels are for the official project, not
for this fork.

<div align="center">

<div style="text-align: center;">
  <picture>
    <img src="assets/logos/repository_logo.png" alt="Repository Logo" width="350px">
  </picture>
</div>

[![Issues Badge][issues-shield]][issues-url]
[![Stars Badge][stars-shield]][stars-url]
[![Downloads Badge][downloads-shield]][downloads-url]
[![License Badge][license-shield]][license-url]

   <p>
      Welcome to OnTheSpot!
      <br />
      <a href="https://discord.gg/GCQwRBFPk9">Join Discord</a>
      ·
      <a href="https://github.com/ots-downloader/onthespot/issues/new?assignees=&labels=bug&projects=&template=bug-report.yml">Report Bug</a>
      ·
      <a href="https://github.com/ots-downloader/onthespot/issues/new?assignees=&labels=enhancement&projects=&template=feature_request.yml">Request Feature</a>
   </p>
   <br>
</div>

This branch provides OnTheSpot as a single-process web application: FastAPI
serves both the API and the compiled Web UI on port `6767`. 


Quick start with Docker Compose:

```bash
mkdir onthespot
cd onthespot
curl -LO https://raw.githubusercontent.com/ots-downloader/onthespot/fastapi-dev/compose.yml
docker compose up -d
```

In Windows PowerShell, type `curl.exe` instead of `curl`.

Open `http://127.0.0.1:6767`, or the mapped address of the Docker/Unraid host.
See the installation guide before deploying so media, configuration, account
sessions, and playlist automation are stored in persistent folders.

Documentation:

1. [**Installation Guide**](docs/INSTALLATION.md)
2. [**Basic Usage Instructions**](docs/USAGE.md)

### Adding a Spotify account

OnTheSpot signs in to Spotify by itself. Open **Accounts → Add account →
Spotify** and choose **Sign in with Spotify**. OnTheSpot shows a short code and
a link. On any device, such as your phone or laptop, open
https://spotify.com/pair, enter the code, and approve the sign-in. This works
in Docker, on Unraid, and over Tailscale or any other remote setup. It needs no
open port, no helper script, and no Spotify developer app. The account must be
Spotify Premium. The older Spotify Connect companion is deprecated,
and its helper script is no longer in this repository.

> [!CAUTION]
> Currently 1 user has reported having their Spotify account locked, the account was returned to them by emailing support. This notice will be updated if any further cases come to our attention.

## Screenshots

![Search](assets/images/search.png)
![Download Queue](assets/images/download_queue.png)
![Settings](assets/images/settings.png)

## Need More Help?

If you have any questions or run into issues while using OnTheSpot, feel free to ask for assistance by:

- [**Opening an Issue**](https://github.com/ots-downloader/onthespot/issues)
- [**Joining Our Discord**](https://discord.gg/GCQwRBFPk9)

## Contributing

If you encounter bugs, have suggestions, or would like to help translate the app to your native language don't hesitate to [**open an issue**](https://github.com/ots-downloader/onthespot/issues) or submit a pull request.

## Disclaimer

OnTheSpot is intended to be used in compliance with DMCA, Section 1201, for educational, private and fair use.
OnTheSpot contributors are not responsible for any misuse of the program or source code.

For further information, please see the following [**disclaimer**](DISCLAIMER.md).

<!-- Issues Badge -->

[issues-shield]: https://img.shields.io/github/issues/ots-downloader/onthespot?style=flat&label=Issues&labelColor=001224&color=1DB954
[issues-url]: https://github.com/ots-downloader/onthespot/issues

<!-- Stars Badge -->

[stars-shield]: https://img.shields.io/github/stars/ots-downloader/onthespot?style=flat&label=Stars&labelColor=001224&color=1DB954
[stars-url]: https://github.com/ots-downloader/onthespot/stargazers

<!-- Downloads Badge -->

[downloads-shield]: https://img.shields.io/github/downloads/ots-downloader/onthespot/total.svg?style=flat&label=Downloads&labelColor=001224&color=1DB954
[downloads-url]: https://github.com/ots-downloader/onthespot/releases/

<!-- License Badge -->

[license-shield]: https://img.shields.io/github/license/justin025/onthespot?style=flat&label=License&labelColor=001224&color=1DB954
[license-url]: https://github.com/ots-downloader/onthespot/blob/main/LICENSE

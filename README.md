<div align="center">

<img src="docs/assets/logo.png" width="112" alt="Rust Booster logo">

# Rust Booster

**Boost every game in one click.** A fast, safe, open-source game booster for Windows, Linux and macOS, written in Rust.

[![Build](https://github.com/Aaditya-Shah/rust-booster/actions/workflows/build.yml/badge.svg)](https://github.com/Aaditya-Shah/rust-booster/actions/workflows/build.yml)
[![Latest release](https://img.shields.io/github/v/release/Aaditya-Shah/rust-booster?color=ff6036)](https://github.com/Aaditya-Shah/rust-booster/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/Aaditya-Shah/rust-booster/total?color=ffb840)](https://github.com/Aaditya-Shah/rust-booster/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-34d399)](LICENSE)
![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20Linux%20%7C%20macOS-60a5fa)
[![Stars](https://img.shields.io/github/stars/Aaditya-Shah/rust-booster?style=social)](https://github.com/Aaditya-Shah/rust-booster/stargazers)

**🎉 Rust Booster 0.3.0 is out for Windows, Linux and macOS, now with one-click Optimize to free RAM, and there's an app for Android and iPhone too. [Get it here](https://github.com/Aaditya-Shah/rust-booster/releases/tag/v0.3.0).**

[**Download**](#download) · [**Website**](https://skillaaditya.me/rust-booster/) · [**Features**](#features) · [**Screenshots**](#screenshots)

<img src="docs/screenshots/dashboard.png" alt="Rust Booster dashboard" width="900">

</div>

## Why Rust Booster?

- **One click, fully reversible.** Closes background apps, switches to performance power, frees memory and launches your game at high priority. When you quit, everything goes back.
- **Native and light.** A single small Rust binary. It starts instantly and uses almost no CPU while you play.
- **Honest and safe.** No ads, no telemetry, no account. Every change is logged and can be undone, and anything that needs admin asks first.
- **Really cross-platform.** The same app on Windows, Linux and macOS, with each OS's own power, memory and startup tools.

## Features

| | |
|---|---|
| 🎮 **Game library** | Finds games from Steam, Epic Games, GOG and Heroic, plus anything you add. Favourites, search, filters, play stats. |
| ⚡ **One-click boost** | Per-game profiles: close chosen apps, high CPU priority, performance power mode, memory clean-up, DNS flush, Feral GameMode on Linux. Ends and restores itself when the game closes, and even recovers after a crash or power cut. |
| 📈 **Live monitor** | CPU per core, memory, GPU load, temperatures, disks and network, with smooth live charts and a health score. |
| 🧹 **Optimize** | One click closes background apps to free RAM, except the apps on your keep list. Shows how much memory it freed. `Ctrl+O`. |
| 🧩 **Processes** | Closable apps show in red with a Close button, heavy ones flagged. System processes are always protected. Change priority or keep any app. |
| 🧹 **Memory clean-up** | Working-set trim on Windows, page-cache drop on Linux, `purge` on macOS. |
| 📡 **Latency check** | Latency, jitter and loss to Cloudflare, Google, Quad9, Steam, Epic and Xbox Live, graded S to D. |
| 🚀 **Startup apps** | Turn apps off at sign-in and back on later. Nothing is deleted. |
| 🎛️ **Tweaks** | Gaming tweaks for each OS, explained in plain English, with one-click undo even after a restart. |
| 🧾 **Activity log** | Every change Rust Booster made, with export. |
| 🎨 **Personalise** | Five accent colours, interface size, animations on or off. `Ctrl+B` to boost, `Ctrl+1…9` to switch pages. |

## Screenshots

<table>
<tr><td><img src="docs/screenshots/games.png" alt="Games"></td><td><img src="docs/screenshots/boost.png" alt="Boost"></td></tr>
<tr><td align="center">Game library</td><td align="center">Boost in progress</td></tr>
<tr><td><img src="docs/screenshots/optimize.png" alt="Optimize"></td><td><img src="docs/screenshots/dashboard.png" alt="Dashboard"></td></tr>
<tr><td align="center">One-click Optimize</td><td align="center">Dashboard</td></tr>
<tr><td><img src="docs/screenshots/processes.png" alt="Processes"></td><td><img src="docs/screenshots/network.png" alt="Network"></td></tr>
<tr><td align="center">Processes</td><td align="center">Latency check</td></tr>
<tr><td><img src="docs/screenshots/tweaks.png" alt="Tweaks"></td><td><img src="docs/screenshots/memory.png" alt="Memory"></td></tr>
<tr><td align="center">Tweaks</td><td align="center">Memory</td></tr>
<tr><td><img src="docs/screenshots/startup.png" alt="Startup apps"></td><td><img src="docs/screenshots/activity.png" alt="Activity"></td></tr>
<tr><td align="center">Startup apps</td><td align="center">Activity log</td></tr>
</table>

<sub>Screenshots use the built-in demo mode (`--demo`), so all system data shown is made up.</sub>

## Download

| System | File | How to run |
|---|---|---|
| **Windows 10/11** | [RustBooster-windows-x64.zip](https://github.com/Aaditya-Shah/rust-booster/releases/latest/download/RustBooster-windows-x64.zip) (3.4 MB) | Unzip and run `Rust Booster.exe`. If SmartScreen warns, choose *More info → Run anyway*. |
| **Linux x64** | [RustBooster-linux-x64.tar.gz](https://github.com/Aaditya-Shah/rust-booster/releases/latest/download/RustBooster-linux-x64.tar.gz) (4.1 MB) | Extract, then run `./install.sh` (adds it to your app menu) or `./rust-booster`. |
| **macOS 11+** | [RustBooster-macos-universal.dmg](https://github.com/Aaditya-Shah/rust-booster/releases/latest/download/RustBooster-macos-universal.dmg) (7.0 MB, Apple Silicon and Intel) | Drag to Applications. First launch: right-click → *Open* (the app isn't notarised yet). |
| **Android 8+** | [RustBooster-android.apk](https://github.com/Aaditya-Shah/rust-booster/releases/download/v0.1.0/RustBooster-android.apk) (15 MB) | Open the APK on your phone and allow *Install unknown apps* when Android asks. |
| **iPhone and iPad, iOS 15+** | [RustBooster-ios-unsigned.ipa](https://github.com/Aaditya-Shah/rust-booster/releases/download/v0.1.0/RustBooster-ios-unsigned.ipa) (4 MB) | Not on the App Store yet, and iOS only installs signed apps. Sideload it with [AltStore](https://altstore.io) or [Sideloadly](https://sideloadly.io) and your own Apple ID (a free ID needs re-signing every 7 days), or sign it with an Apple Developer account. |

All versions are on the [Releases page](https://github.com/Aaditya-Shah/rust-booster/releases). Every commit is also built by [GitHub Actions](https://github.com/Aaditya-Shah/rust-booster/actions).

## On your phone

The Android and iPhone apps share the desktop app's look and do what each phone system allows, without root or jailbreak.

<p>
<img src="docs/screenshots/mobile/android-home.png" alt="Home" width="200">
<img src="docs/screenshots/mobile/android-games.png" alt="Games" width="200">
<img src="docs/screenshots/mobile/android-boost.png" alt="Game mode" width="200">
<img src="docs/screenshots/mobile/ios-games.png" alt="iPhone checklists" width="200">
</p>

| Feature | Android | iPhone |
|---|---|---|
| Live CPU, memory, battery, heat and storage | ✅ | ✅ |
| Games list with a Play button and per-game settings | ✅ | – iOS doesn't let apps see other apps |
| Game mode: Do Not Disturb while you play | ✅ after you allow it once | – use a Focus from Control Center |
| Play timer and break reminder | ✅ | ✅ |
| Latency test | ✅ | ✅ |
| Closing other apps, overclocking | – not possible without root | – not possible |

The app says plainly inside which of these your phone allows. Screenshots use made-up demo data.

## What works where

| Feature | Windows | Linux | macOS |
|---|---|---|---|
| Game library | Steam, Epic, GOG | Steam, Heroic | Steam, Epic, Heroic |
| Close background apps | ✅ | ✅ | ✅ |
| High priority for games | ✅ | needs root | needs password |
| Performance power mode | power plans | power-profiles-daemon | needs password |
| Memory clean-up | working-set trim | drop caches (root) | purge (password) |
| Startup apps | Registry + Startup folder | autostart entries | launch agents |
| GPU load | NVIDIA | AMD, Intel, NVIDIA | – |

## Safety

- Rust Booster saves the old value before every tweak and restores it on undo.
- **Crash-safe restore:** a running boost is saved to disk, so if Rust Booster or your PC crashes mid-game, the next launch puts your power mode back and offers to reopen the apps it closed.
- It only closes apps on your list, never system processes.
- Anything that needs admin or root asks inside the app first, then your system shows its own UAC or password prompt.
- It makes no network connections except the latency check you start yourself.

## Build from source

```sh
git clone https://github.com/Aaditya-Shah/rust-booster
cd rust-booster
cargo run --release
```

The phone app lives in [`mobile/`](mobile) and is built by the *Mobile* workflow: `mobile/android/build-apk.sh` (Android SDK, NDK and `cargo-ndk`) and `mobile/ios/build-ios.sh` (a Mac with Xcode). `cargo run --release` in `mobile/` opens a phone-sized preview on a computer, and `--demo` shows made-up data.

Needs Rust 1.85 or newer. No extra system libraries are needed to build on Linux. Run with `--demo` to see the app with made-up data.

## What's new

**0.3.0 (Dec 27, 2026):** Optimize button that frees RAM by closing background apps you don't keep, and red closable rows with a Close button on the Processes page.

**0.2.0 (Dec 25, 2026):** crash-safe restore. If Rust Booster closes unexpectedly during a boost, it undoes the boost the next time it starts.

**Phones (Dec 25, 2026):** Android app (APK) and iPhone app (unsigned .ipa), with live monitor, games list, game mode, latency test and storage.

**0.1.0 (Dec 25, 2026):** first public release, with builds for Windows, Linux and macOS, the game library, one-click boost, live monitor, processes, memory clean-up, latency check, startup apps, tweaks and the activity log.

## Roadmap

- [ ] Tray icon and global hotkeys
- [ ] In-game FPS overlay
- [ ] Lutris and Battle.net libraries
- [ ] Signed and notarised builds
- [ ] Google Play and App Store releases
- [ ] Phone app as a remote panel for the desktop app

Ideas welcome: [open an issue](https://github.com/Aaditya-Shah/rust-booster/issues/new/choose).

## Contributing

Pull requests are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md). If Rust Booster helps you, a ⭐ helps others find it.

## Developer

Made by **Aaditya Shah**: [LinkedIn](https://www.linkedin.com/in/skillaaditya/) · [GitHub](https://github.com/Aaditya-Shah)

## License

[MIT](LICENSE). Uses [egui](https://github.com/emilk/egui), [sysinfo](https://github.com/GuillaumeGomez/sysinfo), the [Inter](https://rsms.me/inter/) typeface (SIL OFL 1.1, see `assets/fonts/Inter-LICENSE.txt`) and [Phosphor](https://phosphoricons.com/) icons (MIT). Rust Booster is an independent project and isn't affiliated with any other game booster.

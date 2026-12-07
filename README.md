<p align="center">
  <img src="docs/logo.png" width="96" alt="LocalDrop">
</p>

<h1 align="center">LocalDrop</h1>

<p align="center">
  Send files, folders and text between your devices on the same network.<br>
  No cloud, no accounts, no internet. Windows, macOS, Linux and iPhone.
</p>

<p align="center">
  <a href="https://github.com/AppLe1101/localdrop/releases/latest"><img src="https://img.shields.io/github/v/release/AppLe1101/localdrop?label=release" alt="Release"></a>
  <a href="https://github.com/AppLe1101/localdrop/actions"><img src="https://img.shields.io/github/actions/workflow/status/AppLe1101/localdrop/ci.yml?label=CI" alt="CI"></a>
  <img src="https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux%20%7C%20iOS-blue" alt="Platforms">
  <img src="https://img.shields.io/badge/core-Rust-orange" alt="Rust">
</p>

<p align="center">
  <a href="https://ablochko.com/products/LocalDrop">Website</a> ·
  <a href="https://github.com/AppLe1101/localdrop/releases/latest">Download</a> ·
  <a href="https://testflight.apple.com/join/BU5TaVSJ">iOS beta (TestFlight)</a> ·
  <a href="README.ru.md">Русский</a>
</p>

<p align="center">
  <img src="docs/screenshots/radar.png" width="760" alt="LocalDrop radar">
</p>

## Why LocalDrop

AirDrop is great, but only inside Apple's ecosystem. Messengers recompress photos and cap file sizes. Cloud drives make a round trip through someone else's server. LocalDrop sends data **directly between your devices over your own network**, at the speed of your Wi-Fi or Ethernet, with no size limit.

## Features

- **Automatic discovery.** Devices running LocalDrop find each other on their own. No IP addresses to type.
- **Files, folders, text and images.** Folders keep their structure. Paste a screenshot or copied files with `Ctrl+V` / `Cmd+V`.
- **Several recipients at once.** Pick devices or select all, then send in one go. Cancel any transfer from the sender's side.
- **Previews.** Thumbnails and text excerpts are shown on the incoming request, file-type icons everywhere else.
- **Encrypted and verified.** QUIC with TLS 1.3 and mutual key checks. Every file is verified with BLAKE3.
- **Pairing code and trusted devices.** A new device shows the same code on both screens. Trusted devices can be accepted automatically.
- **Receive modes.** Accept from everyone, trusted devices only, or nobody. Optionally hide the device from untrusted ones.
- **Links for devices without LocalDrop.** Time-limited link with a QR card, optional PIN, download limits and early revoke. Receive files from a phone browser too.
- **Add a device by IP.** For networks where discovery is blocked (guest Wi-Fi, VPNs, virtual machines).
- **Radar, grid and list views**, a Drop Zone window with a global hotkey, tray, autostart, light and dark themes, transfer history with grouping and date filters.
- **Auto-update** on desktop and a **native iPhone app** built on the same Rust core, with a Share extension.
- **Terminal client** (`localdrop-cli`) with a full-screen interface.

## Screenshots

| Radar and sending | Incoming request |
|:---:|:---:|
| <img src="docs/screenshots/radar.png" width="380"> | <img src="docs/screenshots/incoming.png" width="380"> |

| Several recipients | Links with QR and PIN |
|:---:|:---:|
| <img src="docs/screenshots/multi.png" width="380"> | <img src="docs/screenshots/links.png" width="380"> |

| Drop Zone | iPhone |
|:---:|:---:|
| <img src="docs/screenshots/dropzone.png" width="380"> | <img src="docs/screenshots/ios.png" width="380"> |

## Download

Grab the latest build from [Releases](https://github.com/AppLe1101/localdrop/releases/latest).

| System | File |
|---|---|
| Windows | `LocalDrop_*_x64-setup.exe` (recommended) or `.msi` |
| macOS | `.dmg` (`aarch64` for Apple Silicon, `x64` for Intel) |
| Linux | `.AppImage`, `.deb` or `.rpm` |
| iPhone | [TestFlight](https://testflight.apple.com/join/BU5TaVSJ) (iOS 17 or later) |
| Terminal | `localdrop-cli-*` archives |

> Desktop builds are not signed with a publisher certificate yet, so your system may show a warning on first launch.

<details>
<summary><b>Windows</b></summary>

SmartScreen: **More info → Run anyway**. Allow access on *private networks* in the firewall prompt, otherwise other devices will not see this PC.
</details>

<details>
<summary><b>macOS</b></summary>

Drag LocalDrop to Applications and open it with right click → **Open**. If macOS says the app is damaged:

```bash
xattr -cr /Applications/LocalDrop.app
```

Allow **Local Network** access when asked (System Settings → Privacy & Security → Local Network).
</details>

<details>
<summary><b>Linux</b></summary>

AppImage needs FUSE 2 (`libfuse2` on Ubuntu, `fuse2` on Arch):

```bash
chmod +x LocalDrop_*.AppImage
./LocalDrop_*.AppImage
```

The tray icon in GNOME needs the AppIndicator extension. The global hotkey works on X11 but not on Wayland. If the window is blank, try `WEBKIT_DISABLE_DMABUF_RENDERER=1`.
</details>

## Quick start

1. Open LocalDrop on two devices on the same network. Each one appears on the other's radar.
2. Drag a file or folder onto a device, or click the device and pick files, or paste with `Ctrl+V`.
3. The receiver sees a card with a code. If it matches the sender's code, press **Accept** (or **Accept and trust**).
4. To send to several devices, use the multi-select button in the bottom bar.

Received files go to `Downloads/LocalDrop`. You can change the folder in Settings.

### Devices without LocalDrop

Open the **Links** tab, choose an expiry time and optionally a PIN, then **Share files** or **Receive from browser**. Scan the QR with a phone camera.

> Links use plain HTTP **without encryption**, and so does the PIN. Use them only on a network you trust and close links you no longer need.

### Context menu (Windows)

The installer can add **Send with LocalDrop** to the right-click menu of files and folders.

## How it compares

LocalDrop is not the only option, and some of these are better at things it does not do yet.

- **AirDrop** is seamless inside Apple's ecosystem but does not run on Windows or Linux. Google has been bringing AirDrop interoperability to <a href="https://9to5google.com/2026/04/11/android-airdrop-list-of-supported-devices/">a growing list of Android phones</a> through Quick Share. LocalDrop is for the mixed desktop and iPhone case, including Linux.
- **Quick Share** (Google) covers Android and Windows and talks to AirDrop on supported phones. It is closed source.
- **LocalSend** is the closest open-source alternative and already ships on Android as well. LocalDrop's differences are a Rust core with QUIC transport, a pairing code with a trusted-devices list, send cancellation, previews, history with grouping, browser links with PIN and QR, and a terminal client.
- **Browser-based tools** such as PairDrop need no install, but they depend on a signalling server and a browser tab.

## Security

- Each device has a persistent key. Its fingerprint is the device identity.
- A new device is confirmed by an 8-digit code shown on both screens. It protects against accidental and low-effort impersonation, not against a determined attacker already on your network.
- If a known device name suddenly shows a different fingerprint, the sender gets a warning.
- Incoming file names and paths are sanitised. Previews from other devices are decoded and re-encoded before display.
- Nothing is sent to any server. There is no analytics and no account.

## Ports and firewall

| Port | Protocol | Purpose |
|---|---|---|
| 53317 | UDP | Transfers between apps (QUIC) |
| 53318 | TCP | Browser links (only while a link is active) |
| 5353 | UDP | Device discovery (mDNS) |

```bash
sudo ufw allow 53317/udp
sudo ufw allow 53318/tcp
sudo ufw allow 5353/udp
```

## Troubleshooting

**Devices do not see each other**
- Are both devices on the same network? Guest Wi-Fi and client isolation block discovery.
- Virtual machines must use *bridged* networking. NAT mode blocks multicast.
- Check the firewall (table above). On macOS and iOS allow **Local Network** access.
- If discovery cannot work in your network, add the device by IP: **Devices → Add by IP**. Your own address is shown in **Settings**.
- After sleep or a network change the device reappears on the radar within a few seconds.

**A transfer does not start**
- Update the app on both devices. Mismatched protocol versions refuse to talk.
- The receiver may be in *Trusted only* or *Off* mode.

**iPhone**
- iOS suspends apps in the background, so files can be received only while the app is open.

## Terminal client

A full-screen interface for servers and SSH sessions. Download `localdrop-cli-*` from Releases.

```bash
# macOS: remove the quarantine flag
xattr -d com.apple.quarantine ./localdrop-cli

./localdrop-cli                          # interface
./localdrop-cli tui --style oc           # alternative look
./localdrop-cli send 192.168.1.20 file   # one-off send
```

Drag a file into the terminal window to send it. Commands: `/add`, `/text`, `/mode`, `/trust`, `/help`.

## Build from source

You need [Rust](https://rustup.rs), Node.js LTS and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

```bash
git clone https://github.com/AppLe1101/localdrop.git
cd localdrop/app
npm install
npm run tauri dev       # development
npm run tauri build     # installers
```

Builds with auto-update need a signing key (`TAURI_SIGNING_PRIVATE_KEY`).

iPhone app (requires a Mac and Xcode):

```bash
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
./scripts/build-ios.sh
# then open ios/LocalDrop/LocalDrop.xcodeproj
```

## Architecture

All logic lives in Rust crates, the interfaces only connect to them.

```
crates/
├── ld-protocol   message format and protocol version
├── ld-crypto     device keys, fingerprints, trusted devices
├── ld-transport  QUIC and TLS with mutual verification
├── ld-discovery  mDNS announce and browse
├── ld-core       transfers, events, receive modes
├── ld-storage    history (SQLite)
├── ld-web        HTTP server for links and QR cards
├── ld-ffi        Swift bindings (UniFFI)
└── ld-cli        terminal client
app/              Tauri 2 + React (Windows, macOS, Linux)
ios/              SwiftUI on top of ld-ffi
```

## Roadmap

- [ ] Resume interrupted transfers
- [ ] Code signing for Windows and macOS
- [ ] HTTPS option for browser links
- [ ] Android
- [ ] Device avatars
- [ ] English and other interface languages

## Contributing

Issues and pull requests are welcome. For bugs, include your OS, app version and, on iPhone, the text from **Settings → Copy diagnostics**.

## License

[MIT](LICENSE)
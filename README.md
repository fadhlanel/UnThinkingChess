<div align="center">

<img src="assets/unthinkingchess.png" alt="UnThinkingChess" width="92" />

# UnThinkingChess

**A customized fork of [UnChess](https://github.com/7r1ft/UnChess) by [7r1ft](https://github.com/7r1ft).**
Built in Rust as a fast chess overlay, with Stockfish support, configurable hotkeys, a Linux SDL overlay, and a LAN tunnel.

This fork keeps the original UnChess overlay, browser integration, themes, local API, and Windows features while adding the adjustments described below. It is not a drop-in replacement for the upstream project.

## Fork Adjustments

- **Stockfish**: Select Stockfish or the built-in engine. Configure its executable path in the app, or set `STOCKFISH` to a system-installed binary.
- **Configurable hotkeys**: Rebind the toggle, pause, and panic-hide actions from the settings UI instead of relying only on the upstream defaults.
- **Linux SDL overlay**: Linux builds provide a borderless, always-on-top SDL2 status window connected to the local API. This is a status overlay, not the full Windows feature set.
- **LAN tunnel**: The built-in tunnel can expose live game state to another device. Set `UNCHESS_TUNNEL_LAN=1`, then read the generated token from `%LOCALAPPDATA%\UnChess\tunnel.token` and open `/tunnel?token=...`. Keep this on a trusted network.

![Version](https://img.shields.io/badge/version-v2.3.4-81b64c?style=flat-square&labelColor=262421)
![Windows](https://img.shields.io/badge/Windows-10%20%7C%2011-769656?style=flat-square&labelColor=262421)
![Linux](https://img.shields.io/badge/Linux-x86__64%20SDL2-456b2e?style=flat-square&labelColor=262421)
![Sites](https://img.shields.io/badge/sites-Chess.com%20%7C%20Lichess%20%7C%20Duolingo-456b2e?style=flat-square&labelColor=262421)
![RPC](https://img.shields.io/badge/Discord-RPC-5865F2?style=flat-square&labelColor=262421)

<br />

[Releases](https://github.com/fadhlanel/UnThinkingChess/releases) · [Upstream UnChess](https://github.com/7r1ft/UnChess) · [Upstream Docs](https://7r1ft.github.io/UnChess/docs) · [Upstream Forum](https://7r1ft.github.io/UnChess/community)

</div>

---

## Highlights

- **Multi-site Support**: Works on **Chess.com**, **Lichess.org**, and **Duolingo Chess** with automatic tab detection (`tab_ping`) and instant hide on non-chess tabs.
- **Persistent Settings & 2×3 Theme Picker**: Settings save automatically to `%LOCALAPPDATA%\UnChess\settings.tsv`. Switch themes in one click or load a custom `.json`/`.txt` theme.
- **Stealth & Hotkeys**: `WDA_EXCLUDEFROMCAPTURE (0x11)`, zero-console Win32 Toolhelp32 recorder detection, and no-focus-steal hotkeys.
- **3D Beveled Move Classification Badges**: Crisp vector badges for Brilliant, Great, Best, Excellent, Good, Book, Forced, Inaccuracy, Mistake, Blunder, Miss, and Tricky.
- **Real-time Mod API & Discord RPC**: Local HTTP endpoints for JS mods, themes, icons/thumbnails, and live status. Built-in Discord Rich Presence IPC (`1585911772148404227`).
- **Byte-Delta Auto-Updater**: Checks `nightly` or `releases` and patches only changed 4 KB SHA-256 blocks.

## Built-in Themes

| Theme | Background | Accent |
| :--- | :--- | :--- |
| **Chess** | `#24231F` | `#81B64C` |
| **Lichess** | `#161512` | `#3692E7` |
| **Duolingo** | `#131F24` | `#00CD9C` |
| **Solarized Dark** | `#002B36` | `#859900` |
| **Solarized Light** | `#FDF6E3` | `#859900` |
| **Catpuccino** | `#1E1E2E` | `#A6E3A1` |

## Hotkeys

| Key | Action |
| :--- | :--- |
| `F8` / `Insert` | Toggle overlay panel visibility |
| `F9` | Pause / resume engine arrows |
| `F10` | Instant Panic Hide |

## Local HTTP API

| Endpoint | Description |
| :--- | :--- |
| `GET /unchess-local/mods` | Enabled mods with `val`, `b1`, `b2`, `icon`, `thumb` |
| `GET /unchess-local/theme` | Active theme palette, text size, UI scale |
| `GET /unchess-local/rpc` | Discord RPC state, site, color, phase |
| `GET /unchess-local/status` | Live connection status, FEN, best move, eval, engine, arrows, version, depth |

## Quick Start

1. Download `UnThinkingChess-windows-x86_64.exe` (or `.zip`) or `UnThinkingChess-linux-x86_64` (or `.tar.gz`) from [Releases](https://github.com/fadhlanel/UnThinkingChess/releases) and launch it.
2. Load the extension:
   - **Helium / Chrome / Edge / Brave**: `chrome://extensions` → **Developer mode** → **Load unpacked** → select `ext\`.
   - **Zen / Firefox**: `about:debugging` → **This Firefox** → **Load Temporary Add-on** → select `ext-ff\manifest.json`.
3. Open a game on **Chess.com**, **Lichess.org**, or **Duolingo Chess**.

## Build from Source

Build limitations are target-specific. Windows retains the full Win32 overlay, native messaging host, browser integration, and updater. Linux builds only the SDL2 status overlay and local API support; browser tab detection, engine arrows, stealth capture exclusion, native messaging, and the Windows updater remain Windows-only. Other targets build a diagnostic stub and exit.

Linux builds a minimal SDL2 borderless, always-on-top status window. It polls `http://127.0.0.1:47821/unchess-local/status` and displays connection status, best move, evaluation, and engine mode. It uses a built-in bitmap font, so SDL2_ttf is not required. Press `Escape` or close the window to exit.

```powershell
cargo test --manifest-path app\Cargo.toml
cargo build --release --manifest-path app\Cargo.toml
.\app\target\release\UnThinkingChess.exe --gen-blocks .\app\target\release\UnThinkingChess.exe .\app\target\release\UnThinkingChess.blocks
```

On Linux/macOS, use the matching Cargo command with `app/Cargo.toml` to verify the Linux overlay or portability stub.

## Credits

- **Original project (upstream fork source)**: [UnChess](https://github.com/7r1ft/UnChess) by **[7r1ft](https://github.com/7r1ft)** — [Live Forum](https://7r1ft.github.io/UnChess/community) · [Discord (KX Team)](https://discord.gg/QCfm2bWtbw) · [Discord (7anon)](https://discord.gg/483rpFaKNR)
- **Fork & customization**: [UnThinkingChess](https://github.com/fadhlanel/UnThinkingChess) by **[fadhlanel](https://github.com/fadhlanel)**

<div align="center">

Forked from **7r1ft/UnChess** · Maintained by **fadhlanel**

</div>

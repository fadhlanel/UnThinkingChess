<div align="center">

<img src="assets/unthinkingchess.png" alt="UnThinkingChess" width="92" />

# UnThinkingChess

**A customized fork of [UnChess](https://github.com/7r1ft/UnChess) by [7r1ft](https://github.com/7r1ft).**
Built in Rust as a fast chess overlay, with Stockfish support, configurable hotkeys, a Linux SDL overlay, and a LAN tunnel.

This fork keeps the original UnChess overlay, browser integration, themes, local API, and Windows features while adding the adjustments described below. It is not a drop-in replacement for the upstream project.

## Fork Adjustments

- **Auto-Play** — With UnChess Reader 2.4.2 running on a visible Chess.com or Lichess board, open the fourth tab (play icon) on Windows or Linux, or the Auto-Play tab next to Analysis on Web Local or LAN. Choose Best, 2nd or 3rd and a base delay of 0.1–3.0 seconds. Turn on Auto-Play to start. Press Esc on the board, make a manual move or hide the game tab to stop. Use only where automated moves are allowed.
- **Timing** — Fixed uses the selected delay. Adaptive shortens it when your clock runs low. Human Like varies the delay once per turn, usually taking longer in the opening and when ahead on time, and moving faster when behind. If either clock is missing, the app skips the clock comparison. Adaptive and Human Like cap the target at 5% of your remaining time, within 0.1–3.0 seconds. Engine search and browser latency can take longer.
- **Human Like → Auto by time control** — On by default in Human Like. The app uses the starting time plus 40 increments to pick a base delay. Examples include 0.5 s for 1+0, 1.0 s for 3+0, 1.2 s for 3+2, 2.0 s for 10+0, and 2.5 s for 15+10. Reader previews the selected format when the time picker is visible. The opening clocks can correct a stale label. Only an increment that matches the starting time is retained. Once play begins, running low on time does not change a confirmed format. If the format is still unknown, it uses your manual delay. Switch Auto off to adjust it. The Auto-Play tab stays available after a game on Web Local and Web LAN.
- **Move selection** — Timing is independent of Human Auto. Rank follows the app’s candidates including Human Auto and book choices. If the selected rank is missing, the first available candidate is played. **Paired LAN devices can control Auto-Play**. Share the PIN only with trusted users.

- **Human Auto** uses both ratings and the accuracy of the moves played. Against a higher-rated opponent it starts up to 50 points above their rating before rounding to a 50-point step, capped at 2000. For example, 1700 against 1880 starts at 1950. After three graded moves per side it adjusts toward a target. At 1200 Elo each, an opponent averaging 50% gives a target of 67%. Both strength and accuracy are estimates. Review scores the actual moves against the original analysis.
- **Engine** uses the selected Human level when your rating is unavailable. Choosing a fixed 200–2000 preset or Stockfish disables Auto. Install Stockfish separately and select its executable in Windows Settings, set STOCKFISH, or put stockfish on PATH.
- **Configurable hotkeys**: Rebind the toggle, pause, and panic-hide actions from the settings UI instead of relying only on the upstream defaults.
- **Linux panel** — Drag the title to move the panel. Analysis controls arrows, move suggestions and the engine. Review controls move badges. Open Display to choose Overlay, Web Local or Web LAN. F9 pauses analysis while the panel is focused. Escape closes the app. Preferences are saved in `$XDG_CONFIG_HOME/unthinkingchess/settings.json` or `~/.config/unthinkingchess/settings.json`.
- **Linux overlay** — Reload the bundled UnChess Reader 2.3.1 or newer and refresh the game tab. The extension draws click-through arrows and move badges on the board in the browser, including on Wayland. These graphics can appear in screen captures.
- **Display** — Choose Overlay, Web Local or Web LAN in Windows Settings or on the Linux panel. Select an active web mode again to reopen it. Leave the game visible in a separate window. The board uses the bundled Space Grotesk font and vector chess pieces. Select a candidate move to follow its arrow, choose All to compare alternatives, or flip the board.

- **Web board** — Open Style to change the board, choose Classic or Geometric pieces, and customize the colors. Each browser remembers its own choices for that board address. The default is Mono. Both players' names, ratings and clock readings appear when exposed by the game page. Paired LAN viewers can see this information too.
- **Game review** compares both players' accuracy, Best moves and graded moves on Web Local and Web LAN. The category breakdown covers your moves. Totals include only moves observed and graded during this session. The Move classification switch hides the live breakdown and badges per device. The final review opens automatically. Brilliant moves trigger a brief animation on the active display.
- **Results** include checkmate, stalemate, basic insufficient material and repetition. The app tracks consecutive observed positions. [Chess.com](https://support.chess.com/en/articles/8573042-i-got-a-draw-by-repetition-how-did-that-happen) draws on the third occurrence. On [Lichess](https://lichess.org/faq#threefold), a draw can be claimed at three. The app waits for site confirmation or a fifth occurrence.
- **Game endings and Elo** require UnChess Reader 2.3.2. Reload the extension and refresh the game tab. The reader checks the result dialog, board markers and move list for timeouts, resignations, abandonment and repetition. An abandoned game can have a winner. Game Aborted takes priority over a draw in the move list, even after the dialog closes. If a single clock stays at zero while the position and other clock are unchanged for two seconds, the app shows a provisional timeout. A restored clock, another move or the site's result can correct it. Each player's Elo change comes from a signed value or their observed before-and-after ratings. A dash means no change was reported or could be calculated.
- **Arrow colors** — Open Settings and choose swatch 1, 2 or 3 to change that move’s arrow. The choices are saved and also appear on the web board. On Linux, use the palette or select Use theme color to restore a single arrow.

**Connect a phone** — Choose Web LAN and open Share on the host board. Scan the QR code or type the displayed address and enter the six-digit PIN. The server tries port 8787 first and picks a free port if needed. The copied link includes the PIN. Use only a trusted network because LAN traffic uses plain HTTP. Switching to Overlay or closing the app ends sharing. Web Local is loopback only.

![Version](https://img.shields.io/github/v/release/fadhlanel/UnThinkingChess?style=flat-square&color=eeeeee&labelColor=171717)
![Windows](https://img.shields.io/badge/Windows-10%20%7C%2011-769656?style=flat-square&labelColor=262421)
![Linux](https://img.shields.io/badge/Linux-x86%20%7C%20x64%20SDL2-456b2e?style=flat-square&labelColor=262421)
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
- **Windows updates** — The app checks stable releases at startup and every six hours. Select **Check Update** on Home to check manually. When a newer build is available, choose **Yes** in the prompt or select **Update** later. The app verifies the download and restarts automatically. Keep the unpacked `ext` and `ext-ff` folders beside the EXE. If their files change, reload UnChess Reader in your browser and refresh the chess tab. Linux packages use their normal installation process.

## Built-in Themes

| Theme | Background | Accent |
| :--- | :--- | :--- |
| **Mono** | `#101010` | `#ECECEC` |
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

1. Choose x86 (32-bit) or x86_64 (64-bit) from [Releases](https://github.com/fadhlanel/UnThinkingChess/releases). Windows provides .exe and .zip. Linux provides a binary, .tar.gz, .deb and .rpm. Archives include both browser extensions. Installed Linux packages place them under /usr/share/unthinkingchess/.
2. Load the extension:
   - **Helium / Chrome / Edge / Brave**: `chrome://extensions` → **Developer mode** → **Load unpacked** → select `ext\`.
   - **Zen / Firefox**: `about:debugging` → **This Firefox** → **Load Temporary Add-on** → select `ext-ff\manifest.json`.
3. Open a game on **Chess.com**, **Lichess.org**, or **Duolingo Chess**.

## Automatic releases

Every push to main publishes one GitHub Release after all four Windows and Linux builds pass. The workflow uses the package version in app/Cargo.toml as a baseline and adds the number of first-parent commits since that version change to the patch number. For example, the next single-commit push after v2.5.0 produces v2.5.1. A push containing multiple commits can skip patch numbers. Set a higher baseline in Cargo.toml to start a new version series.

The build jobs apply the calculated version before compilation, so the executables, update manifests and Linux packages match their tag. No extra commit or manual tag is required.

## Build from Source

Windows provides the Win32 overlay, native messaging and updater. Linux uses SDL2 and receives browser positions at 127.0.0.1:47821. Both platforms support the built-in engine, Stockfish and browser board.

For Linux builds install SDL2 development files and xdg-utils. The GitHub release workflow builds and tests both architectures before publishing.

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

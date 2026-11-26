<p align="center">
  <img src="assets/logo.png" width="128" alt="Color Hex logo">
</p>

<h1 align="center">Color Hex</h1>

<p align="center">
  A tiny, invisible color picker for Windows.<br>
  Press <b>Win + C</b>, click anywhere, and the color code is in your clipboard.
</p>

<p align="center">
  <a href="https://github.com/barisst/ColorHex/releases/latest/download/ColorHex.exe"><b>⬇ Download ColorHex.exe</b></a>
  &nbsp;·&nbsp; Windows 10 / 11 (64-bit) &nbsp;·&nbsp; ~250 KB &nbsp;·&nbsp; no installation
</p>

<p align="center">
  <img src="docs/picker.png" width="340" alt="Magnifier following the cursor">
  &nbsp;&nbsp;
  <img src="docs/settings.png" width="400" alt="Settings window">
</p>

---

## How to use

1. **Download** [`ColorHex.exe`](https://github.com/barisst/ColorHex/releases/latest/download/ColorHex.exe) (always the latest version — see [Releases](https://github.com/barisst/ColorHex/releases)) and put it in any folder you like (for example `Documents\ColorHex`).
2. **Double-click it once.** Nothing appears — that's expected. It now runs quietly in the background and will start automatically with Windows.
3. Press **Win + C**. A round magnifier follows your mouse and shows the exact pixel under the cursor, its color code and a color preview.
4. **Left-click** to copy the code. You'll see *"Copied to clipboard"* and the magnifier closes.
5. Paste it anywhere with **Ctrl + V**.

| Action | Result |
|---|---|
| **Win + C** | Open / close the color picker |
| **Left click** | Copy the color and close |
| **Right click** (while picker is open) | Open settings |
| **Esc** | Cancel |

> **First launch warning:** Windows SmartScreen may say *"Windows protected your PC"* because the app is not code-signed.
> Click **More info → Run anyway**. The full source code is in this repository.

## Settings

Open the picker with **Win + C**, then **right-click** — or simply run `ColorHex.exe` again while it is already running.

- **Shortcut** — click the button and press a new two-key combination (a modifier such as Ctrl / Alt / Shift / Win + one key).
- **Copy format** — choose what is copied:

  | Format | Example |
  |---|---|
  | HEX *(default)* | `FF8800` or `#FF8800` |
  | RGB | `rgb(255, 136, 0)` |
  | RGB (plain) | `255, 136, 0` |
  | HSL | `hsl(32, 100%, 50%)` |
  | HSV | `hsv(32, 100%, 100%)` |
  | CMYK | `cmyk(0%, 47%, 100%, 0%)` |

- **Include # in HEX code** — off by default, so `FF8800` is copied.
- **Start with Windows** — on by default.
- **Language** — *Automatic* (default) or any supported language.
- **Quit app** — stops Color Hex.

Settings are saved in `ColorHex.ini` next to the exe, so the app is fully portable. Keep the exe in a folder you can write to (not `Program Files`).

## Languages

Available in **English, Türkçe, Deutsch, Español, Français, Русский**.

By default (**Automatic**) the interface follows your Windows display language; any other language falls back to English.
You can pick a specific language in **Settings → Language**.

## Light on resources

- No window, no taskbar button, no tray icon.
- Uses **~0.5 MB of memory** and **0% CPU** while waiting. It simply sleeps until the shortcut is pressed, and Windows' efficiency mode (EcoQoS) is turned on while idle.
- Works with multiple monitors and any display scaling (per-monitor DPI aware).
- Single self-contained exe, written in Rust using only the Windows API.

## Uninstall

1. Right-click in the picker → **Settings** → untick **Start with Windows** → **Quit app**.
2. Delete `ColorHex.exe` (and `ColorHex.ini` if present).

Or from a terminal: `ColorHex.exe --uninstall`

## Command line options

| Option | Description |
|---|---|
| `--settings` | Open the settings window |
| `--quit` | Close the running instance |
| `--uninstall` | Remove from Windows startup and close |
| `--no-autostart` | Run without touching Windows startup |
| `--hook` | Catch the shortcut with a keyboard hook (use if another app grabs Win + C) |

## FAQ

**Win + C opens Copilot instead.**
Color Hex normally takes over Win + C. If another app still wins, change the shortcut in Settings (for example **Ctrl + Shift + C**) or start the app with `--hook`.

**My antivirus complains.**
The app watches the keyboard and mouse only while the picker is open (and, in hook mode, for the shortcut) — that is how it works across all programs. It never sends anything anywhere. Build it yourself from source if you prefer.

## Build from source

Requirements: [Rust](https://rustup.rs) (MSVC toolchain) and the Windows 10/11 SDK (for `rc.exe`, which embeds the icon).

```
git clone https://github.com/barisst/ColorHex.git
cd ColorHex
cargo build --release
```

The exe is created at `target\release\color-hex.exe`. The icon can be regenerated with `assets\make-ico.ps1`.

## License

[MIT](LICENSE)

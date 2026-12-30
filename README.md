<img width="1342" height="832" alt="изображение" src="https://github.com/user-attachments/assets/e258b479-8219-461d-a566-49e9f0e8d61a" />

# ChromaGate

English | [Русский](README.ru.md) | [Deutsch](README.de.md) | [Español](README.es.md) | [Français](README.fr.md) | [Polski](README.pl.md) | [Português](README.pt.md) | [Türkçe](README.tr.md)

ChromaGate is a Windows app that changes your monitor's color and gamma for a particular game or program. When you switch to the game, its preset turns on. When you switch away, your previous color comes back.

The interface supports Russian, English, German, Spanish, French, Polish, Portuguese, and Turkish. It picks your Windows language automatically, and you can change it on the Advanced tab.

## What it does

- Keeps a set of presets for each game. A preset sets color temperature, brightness, hue, contrast, saturation and gamma.
- Turns a preset on when the game window is active, on the monitor that window is on.
- Finds the window by `.exe` name, window title (full or partial) or a regular expression. A preset can have its own program.
- Switches presets with keys, key combinations or mouse buttons.
- Shows the normal color while you hold a compare key.
- Shows an approximate live preview using a frame from the program window.
- Exports and imports presets and profiles as JSON files, and profiles as `CG2:` text codes.
- Runs in the tray and can start with Windows.
- Lets you leave chosen monitors untouched.

## Graphics card support

| Setting | AMD | NVIDIA | Other |
| --- | --- | --- | --- |
| Saturation, hue | Driver (ADL) | Driver (NvAPI) | Not available |
| Brightness, contrast, temperature | Driver (ADL) | Gamma ramp | Gamma ramp |
| Gamma | Gamma ramp | Gamma ramp | Gamma ramp |

The NvAPI functions for saturation and hue are not documented by NVIDIA, so a driver update could break them.

On a PC with the AMD driver loaded, a monitor connected to a third vendor's graphics gets gamma only.

## Install

You need 64-bit Windows 10 or later.

1. Download `chromagate.exe` from the [Releases](../../releases) page.
2. Put it in a folder you can write to, such as `D:\Apps\ChromaGate`. The app saves its settings next to the `.exe`, so avoid `Program Files`.
3. Run it.

The `.exe` isn't code-signed, so Windows SmartScreen may warn you the first time.

## First steps

1. On the "My games" tab, click "Add game" and pick a running program or an `.exe` file.
2. You get two presets, "Normal" and "Bright". F8 switches between them.
3. Click a preset and move the sliders. Changes apply and save right away.

To turn color correction off, click "Turn color off" at the top or in the tray menu.

Closing the window sends ChromaGate to the tray. To quit, right-click the tray icon and choose "Exit".

## If Windows rejects a strong gamma

Windows limits how far the gamma ramp can change. The "Advanced" tab has a button that lifts the limit. It asks for administrator rights, sets `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ICM\GdiICMGammaRange` to `256`, and takes effect after a restart.

To undo it, delete that registry value and restart.

## Files the app creates

| File | Contents |
| --- | --- |
| `config.json` | Your games, presets and settings |
| `originals.json` | The color each monitor had before ChromaGate changed it |
| `config.json.bak`, `originals.json.bak` | Copy of a file the app couldn't read |
| `config.before-import-*.json` | Settings saved before a full import |
| `crash.log` | Crash details |

If the app or the PC crashes while a preset is on, start ChromaGate and click "Turn color off" to restore the saved color.

## Games and anti-cheat

ChromaGate doesn't inject code into games or read their memory. It changes color through the graphics driver and Windows. It checks which window is active, asks Windows for that process's file name, and polls the keyboard and mouse buttons for your hotkeys. For the preview it captures the program window, and only while ChromaGate itself is active.

No anti-cheat vendor has approved it. Check the rules of your game and use it at your own risk.

## Build from source

Install [Rust](https://rustup.rs) with the MSVC toolchain, then run:

```bat
cargo test
cargo build --release
```

The app is written to `target\release\chromagate.exe`. `build.bat` builds it and copies it to the project folder.

## Credits

The interface uses [egui](https://github.com/emilk/egui). The NVIDIA function IDs come from [NvAPIWrapper](https://github.com/falahati/NvAPIWrapper).

## License

[MIT](LICENSE)

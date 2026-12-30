# Changelog
## 1.3.1 — Hotkey and monitor switching fixes

Fixes
- **AltGr layouts in hotkey capture**: on layouts that use AltGr (Ukrainian, German, Polish and others), Windows reports an extra Left Ctrl together with Right Alt; the phantom Ctrl is now ignored, so Right Alt binds correctly instead of producing Ctrl+Alt.
- **Left/right modifier keys**: Left and Right Ctrl, Alt, Shift and Win are now distinct bindable keys with proper names; added names for Pause, Print Screen, Left/Right Win, Menu, NumLock and Num /.
- **Typing no longer triggers hotkeys**: global hotkeys stay inactive while you type in a text field of the app window.
- **Hotkey capture cancelled on focus loss**: Alt+Tab away while assigning a key no longer captures keys pressed in another program.
- **Monitor changes are handled automatically**: connecting or disconnecting a monitor, or changing the primary display, is detected (with debouncing) and the current color setup is reapplied, because Windows may reset gamma after topology changes. Reapplying no longer clears the preset selected in the editor.
- **Monitor exclusion edge cases**: when every monitor is excluded, or the app window is on an excluded monitor, the remaining active monitor still receives color instead of applying nothing; the monitor list shows the effective selection and the status bar explains it.
- **Moving a preset within the same profile no longer creates a duplicate**.
- **Imported language applies immediately**: importing settings with another language switches the interface and window title at once, without a restart.

## 1.3.0 — NVIDIA Support

What's new
- **Automatic GPU detection**: detects whether each monitor runs on NVIDIA, AMD, or another GPU and shows the GPU name in the editor (and on hover in the monitor list).
- **NVIDIA Control Panel scales**: on NVIDIA GPUs, sliders now match NVIDIA's own ranges:
  - Brightness: `0%–100%` (default `50%`)
  - Contrast: `0%–100%` (default `50%`)
  - Gamma (GDI): `0.30–2.80`, step `0.01` (default `1.00`)
  - Digital vibrance: `0%–100%` (default `50%`)
  - Hue: `0°–359°` (default `0°`)
  - Color temperature stays available as an optional toggle.
- **Per-channel RGB controls (NVIDIA)**: adjust Brightness, Contrast, and Gamma for **All channels**, **Red**, **Green**, or **Blue** independently. Stored as optional `rgb` data so existing configs and `CG2:` codes remain compatible.
- **Translations**: new NVIDIA labels added to all 8 languages.

Fixes
- **Contrast at minimum no longer disables the ramp**: keeps a tiny non-zero contrast slope and retries with a Windows-safe clamped gamma ramp if `SetDeviceGammaRamp` rejects extreme values.
- **Multi-monitor NvAPI fix**: resolves each monitor's active `outputId` via `NvAPI_GetAssociatedDisplayOutputId` instead of always using `0`.
- **Resilient hue handling**: Digital Vibrance still works when hue APIs are missing or unsupported; hue errors no longer block presets with hue at `0°`.
- **Consistent AMD preview**: presets with per-channel `rgb` imported from NVIDIA now match what AMD actually applies on screen.

## 1.2.0

- Added UI translations for English, German, Spanish, French, Polish, Portuguese, and Turkish alongside Russian
- Picks the interface language from Windows on first launch, with a language selector on the Advanced tab

## 1.1.0

First public release.

- Per-game color and gamma presets with automatic switching by window
- AMD (ADL) and NVIDIA (NvAPI) support, gamma ramp through Windows GDI
- Hotkeys, compare key, live preview, tray icon, autostart
- Import and export as JSON or `CG2:` codes
- No built-in presets: you add your own games

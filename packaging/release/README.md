# UnlockTheFps 0.4.4

Quick install: extract the entire player ZIP and open the included UnlockTheFps.me3 with ModEngine3. Keep the DLL and INI files together. Existing setups can merge the native entry into their own profile and keep their INI when updating.

[English](README.md) | [简体中文](README.zh-CN.md)

Unlock Elden Ring's 60 FPS cap in exclusive fullscreen, borderless, and windowed modes. Set a
custom 10–1000 FPS limit, keep VSync enabled, and use high-refresh-rate displays without changing
NVIDIA or AMD driver profiles.

Tested with The Convergence and Seamless Co-op.

## Game compatibility

App 1.17.1 and 1.17.2 each have one match for the two frame-limit signatures and the refresh signature. Both complete regression contexts match the 1.17 samples byte for byte. Display timing and frame pacing on these builds still need an in-game check.

- Elden Ring App Ver. 1.16.2 / Calibrations Ver. 1.16.1.
- Elden Ring App Ver. 1.17 / Calibrations Ver. 1.17.

The existing 0.4.3 DLL was verified against App Ver. 1.17; no binary change or configuration change
was required. UnlockTheFps patches executable code and does not read regulation or game-data files,
so a Calibrations-only change does not directly affect it.

## Features

- Configurable software frame-rate limit from 10 to 1000 FPS.
- FPS unlocking in exclusive fullscreen, borderless, and windowed modes.
- VSync remains available in all three display modes.
- High-refresh display-mode selection in exclusive fullscreen.
- Selects the supported mode closest to the requested refresh rate, including fractional modes
  such as 119.88 Hz and 240.016 Hz.
- Can disable exclusive-fullscreen VSync only for the modded process.
- Does not modify driver profiles, save files, or the game executable on disk.
- English and Simplified Chinese documentation included.

Version 0.4.3 also contains DXGI compatibility fixes for overlays that hook before or after the
mod, later interface expansion, and implementations whose COM vtable begins at a memory-region
boundary. Do not run another FPS unlocker at the same time.

## Requirements and online warning

The Windows x64 DLL imports VCRUNTIME140.dll. If it is missing, install the Microsoft Visual C++ v14 x64 Redistributable. https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist/

- 64-bit Windows.
- Elden Ring.
- A current [ModEngine3](https://me3.help/en/latest/) version with native DLL, `load_early`, and
  initializer support.

**This mod patches game-process memory. Do not use it with Easy Anti-Cheat or official
matchmaking.** Use ModEngine3's protected environment or another explicitly supported offline
setup. Seamless Co-op is supported because it does not use Elden Ring's official matchmaking.

## Before installing: `.me3` profiles and paths

A current ModEngine3 profile has a name such as `eldenring-default.me3`. It is a plain-text file
that uses TOML syntax. Use the `.me3` profile selected by your launcher.

Paths in a ModEngine3 profile are resolved relative to that `.me3` file. They are not automatically
relative to the game directory or to `me3.exe`.

## Easy installation: ME3 Manager

[ME3 Manager](https://2pz.github.io/me3-manager-help/) is an optional third-party graphical
interface for ModEngine3.

1. Install [ModEngine3](https://me3.help/en/latest/). ME3 Manager can also guide you through
   installation on first launch.
2. Open ME3 Manager and select Elden Ring and the profile you want to use.
3. Drag the downloaded UnlockTheFps ZIP archive into the Manager and follow its prompts.
4. Open UnlockTheFps's advanced native options and set:
   - Load early: enabled
   - Initializer type: function
   - Initializer function: `unlock_the_fps_init`
5. Launch Elden Ring from ME3 Manager.

The wording may vary slightly by Manager version. The generated native entry must include:

```toml
load_early = true
initializer = { function = "unlock_the_fps_init" }
```

## Manual ModEngine3 installation

These instructions apply to the standard Windows installation and the official portable package.

1. Find the `.me3` profile that you actually launch.

   Standard Windows default:

   ```text
   %LOCALAPPDATA%\garyttierney\me3\config\profiles\eldenring-default.me3
   ```

   In a portable release, `eldenring-default.me3` is in the directory where ModEngine3 was
   extracted.

2. Beside the `.me3` profile, create a `natives` folder if necessary and extract the complete
   `UnlockTheFps` folder into it:

   ```text
   <profile folder>\
   |-- eldenring-default.me3
   |-- eldenring-mods\
   `-- natives\
       `-- UnlockTheFps\
           |-- UnlockTheFps.dll
           |-- UnlockTheFps.ini
           |-- UnlockTheFps.zh-CN.ini
           |-- README.md
           |-- README.zh-CN.md
           |-- RELEASE_NOTES.md
           |-- LICENSE.md
           `-- THIRD_PARTY_NOTICES.md
   ```

3. Keep the profile's existing contents and append:

   ```toml
   [[natives]]
   enabled = true
   load_early = true
   initializer = { function = "unlock_the_fps_init" }
   path = 'natives/UnlockTheFps/UnlockTheFps.dll'
   ```

4. Save and launch the same profile. With the standard installation, double-click the `.me3` file
   or run:

   ```text
   me3 launch -p eldenring-default
   ```

   With the official portable release, run `launch-eldenring-mods.bat`.

The `natives` folder name is a convention, not a requirement. For another layout, keep all
UnlockTheFps files together and make `path` point from the selected `.me3` profile to the DLL.

## The Convergence installation

1. Extract the complete `UnlockTheFps` folder into the main `ConvergenceER` directory:

   ```text
   ConvergenceER/
   |-- me3/
   |-- mod/
   |-- UnlockTheFps/
   `-- Start_Convergence.bat
   ```

2. Open the profile that matches the setup:
   - Without Seamless Co-op: `ConvergenceER\me3\convergence.me3`
   - With Seamless Co-op: `ConvergenceER\me3\convergence - seamless.me3`
3. Append:

   ```toml
   [[natives]]
   enabled = true
   load_early = true
   initializer = { function = "unlock_the_fps_init" }
   path = './../UnlockTheFps/UnlockTheFps.dll'
   ```

4. Save the profile and launch The Convergence normally with its launcher.

## Configuration

Edit `UnlockTheFps.ini` beside `UnlockTheFps.dll`, then restart the game. Settings are not
hot-reloaded.

`UnlockTheFps.zh-CN.ini` is a translated example. The DLL reads `UnlockTheFps.ini` only.

```ini
[FRAMERATE]

target_framerate = 120
unlock_refresh_rate = 1
fullscreen_vsync = 1
fullscreen_refresh_rate = 0
```

### `target_framerate`

Sets the software frame-rate limit in every display mode. Accepted values are integers from 10 to
1000.

### `unlock_refresh_rate`

Removes Elden Ring's forced 60 Hz value used by exclusive fullscreen. The recommended value is `1`.

### `fullscreen_vsync`

- `1` keeps VSync enabled in exclusive fullscreen.
- `0` disables VSync only inside the modded process. This may cause visible tearing but does not
  change the driver profile.

Borderless and windowed modes retain the normal presentation behavior chosen by Elden Ring and
Windows.

### `fullscreen_refresh_rate`

When set to `0`, `target_framerate` is also used as the requested exclusive-fullscreen refresh
rate. A separate value can be requested, for example:

```ini
target_framerate = 120
fullscreen_refresh_rate = 240
```

This limits the game to 120 FPS while requesting a 240 Hz exclusive-fullscreen display mode.

## Requested versus actual refresh rate

The configured refresh rate is a request, not a guarantee. Available modes depend on the monitor
EDID, resolution, cable bandwidth, GPU, driver, HDR, color depth, and Display Stream Compression.

UnlockTheFps selects the supported DXGI mode with the smallest difference from the requested value.
If two modes are equally close, the higher one is preferred. For example, if 3840x2160 exposes only
120.000 and 240.016 Hz:

- a 120 Hz request selects 120.000 Hz;
- a 165 Hz request selects 120.000 Hz because it is closer;
- a 240 Hz request selects 240.016 Hz.

The selected mode is recorded in `UnlockTheFps.log`:

```text
selected 3840x2160 exclusive-fullscreen mode at 120.000 Hz via ResizeTarget (requested 165 Hz)
```

The software frame limit and synchronized refresh ceiling are separate. If `target_framerate` is
165 but exclusive-fullscreen VSync synchronizes to 120 Hz, presentation is limited to at most
120 FPS. CPU, GPU, and game workload may lower it further.

## Troubleshooting

### `UnlockTheFps.log` is not created

Confirm that:

- you launched the same `.me3` profile that you edited;
- the DLL exists at the configured relative path;
- `load_early` is `true`;
- the initializer is exactly `unlock_the_fps_init`.

### Settings do not change

Edit `UnlockTheFps.ini`, not `UnlockTheFps.zh-CN.ini`, and restart the game.

### Exclusive fullscreen remains at 60 Hz

Set `unlock_refresh_rate = 1` and inspect `UnlockTheFps.log` for the mode advertised and selected by
DXGI. Also confirm that another FPS unlocker is not loaded.

### I cannot find a `.toml` file or `mods/eldenring`

Edit the `.me3` profile you launch. The old `.toml` filename and a `mods/eldenring` directory are
not required. Paths are relative to the `.me3` file.

## Uninstallation

In ME3 Manager, disable or remove UnlockTheFps from the selected profile. For a manual install,
remove the UnlockTheFps `[[natives]]` block and delete the installed `UnlockTheFps` folder.

The mod makes no permanent changes to Elden Ring.

## Source, issues, and license

Source code and issue tracker:
[github.com/YmdElfDev/EldenRing-UnlockTheFps](https://github.com/YmdElfDev/EldenRing-UnlockTheFps)

When reporting a problem, include the game version, ModEngine3 version, display mode,
`UnlockTheFps.ini`, `UnlockTheFps.log`, and the relevant `.me3` native block.

Version 0.4.4 is licensed under GPL-3.0-only. See LICENSE, LICENSES/ and THIRD_PARTY_NOTICES.md.

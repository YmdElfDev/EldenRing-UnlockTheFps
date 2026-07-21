# UnlockTheFps

[English](README.md) | [简体中文](README.zh-CN.md)

`UnlockTheFps.dll` is a 64-bit Rust native mod for Elden Ring and ModEngine3. It ports the
frame-time and fullscreen refresh-rate memory patches from
[`luca2040/EldenRingAutoFPSUnlocker`](https://github.com/luca2040/EldenRingAutoFPSUnlocker)
into the game process.

The mainline version supports high-refresh-rate VSync in exclusive fullscreen. In addition to
applying the memory patches synchronously in ModEngine3's `before_game_main` phase, it captures
the game's DXGI swap chain, selects the supported fullscreen display mode closest to the
configured refresh rate, and controls the fullscreen `Present` synchronization interval.
Windowed and borderless presentation keep the interval selected by the game.

The repository keeps three user-facing versions:

- `main`: verified high-refresh-rate VSync support in exclusive fullscreen.
- `legacy/manual-driver-vsync-off`: initial memory-patch version; the driver must override the
  game's VSync.
- `legacy/process-local-vsync-off`: verified process-local VSync-off behavior in exclusive
  fullscreen.

## Build and deploy

Run from PowerShell:

```powershell
.\build.ps1
```

The script builds with the `x86_64-pc-windows-msvc` target and deploys these files without
overwriting an existing INI:

```text
mods/eldenring/UnlockTheFps/UnlockTheFps.dll
mods/eldenring/UnlockTheFps/UnlockTheFps.ini
mods/eldenring/UnlockTheFps/UnlockTheFps.zh-CN.ini
```

Use `./build.ps1 -NoDeploy` to build only.

After moving the source project elsewhere, pass the ModEngine3 directory explicitly:

```powershell
.\build.ps1 -ModEngineRoot "D:\Apps\ModEngine"
```

## ModEngine3 configuration

For exclusive-fullscreen support, early loading and the named initializer are required:

```toml
[[natives]]
enabled = true
load_early = true
initializer = { function = "unlock_the_fps_init" }
path = "mods/eldenring/UnlockTheFps/UnlockTheFps.dll"
```

The DLL resolves its INI and log relative to its own module path, not the ModEngine3 working
directory. `UnlockTheFps.log` is recreated beside the DLL on every launch.

`load_early` moves the DLL from `after_game_main` to `before_game_main`. The initializer waits for
the background patch worker to finish before ModEngine3 lets the game continue. The plain native
configuration remains compatible, but it does not provide this ordering guarantee.

## INI

The DLL reads only the file named `UnlockTheFps.ini`. `UnlockTheFps.zh-CN.ini` is a translated
reference with identical keys; copy its comments and values into `UnlockTheFps.ini` if desired.

```ini
[FRAMERATE]
target_framerate = 120
unlock_refresh_rate = 1
fullscreen_vsync = 1
fullscreen_refresh_rate = 0
```

`target_framerate` accepts integer values from 10 through 1000. `unlock_refresh_rate` controls
the game's fullscreen 60 Hz constant and does not change the Windows desktop refresh rate.
`fullscreen_vsync` selects a fullscreen `SyncInterval` of 1 when enabled and 0 when disabled.
`fullscreen_refresh_rate = 0` uses `target_framerate` as the requested display refresh rate;
otherwise it accepts an integer from 10 through 1000. Both forms specify a request, not a
guaranteed exact mode. The closest enumerated mode for the game's current resolution and DXGI
format is selected, so fractional modes such as 119.88 or 240.016 Hz remain valid.

### Requested and actual refresh rates

The mod cannot create a display mode that DXGI and the graphics driver do not advertise. The
available list depends on the monitor EDID, resolution, connection bandwidth, GPU driver, pixel
format, HDR/color-depth settings, and sometimes DSC. A refresh rate shown at another resolution
or under different display settings may therefore be unavailable to the game.

Selection uses the smallest absolute difference from the request. For example, if 3840x2160
offers 120.000 and 240.016 Hz but no 144 or 165 Hz mode:

- a 120 Hz request selects 120.000 Hz;
- a 165 Hz request selects 120.000 Hz, because the differences are 45 and about 75 Hz;
- a 240 Hz request selects 240.016 Hz.

If two modes are equally close, the higher mode is preferred. The authoritative result is the
`selected ... mode at ... Hz` line in `UnlockTheFps.log`.

`target_framerate` remains the game's software frame limit, while the selected display mode is
the VSync ceiling. With a 165 FPS limit and an actual 120 Hz synchronized mode, VSync therefore
limits presentation to at most 120 FPS. Exact 165 Hz VSync is possible only when the current
display configuration exposes a 165 Hz mode.

## Fullscreen VSync

Early synchronous patching alone was verified to leave exclusive fullscreen at 60 FPS when the
driver honors the application setting. A later process-local VSync-off hook was verified to
reach 120 FPS, proving that the remaining cap comes from the fullscreen presentation path. This
branch hooks `ResizeTarget` and `SetFullscreenState`, enumerates modes with
`IDXGIOutput::GetDisplayModeList`, and keeps `SyncInterval=1` when fullscreen VSync is enabled.

If the configured resolution has no exact requested mode, the closest supported refresh rate is
used and recorded in `UnlockTheFps.log`. A fixed-refresh display that supports 60 and 144 Hz but
not 120 Hz cannot provide perfectly even traditional 120 Hz VSync; VRR displays do not have the
same cadence limitation.

All changes made by this DLL are in the current game process. Launching the official game without
ModEngine3 leaves the original frame limit and VSync behavior intact.

Do not use memory-patching mods with Easy Anti-Cheat or in the official online mode.

## License

This project is distributed under the MIT License. The project integration and new DXGI code are
copyright (c) 2026 YmdElf. The original copyright and permission notice for the adapted
Luca2040 code are retained as required by the MIT License; additional upstream attribution is in
`THIRD_PARTY_NOTICES.md`.

## Implementation notes

- `DllMain` only records the module handle and starts a worker; file I/O and scanning run outside
  the Windows loader lock.
- Only executable PE sections are scanned.
- A patch is rejected when a signature matches more than one address.
- Memory writes use `VirtualProtect`, instruction-cache flushing, and read-back verification.

The signatures were also checked offline against the locally installed Elden Ring 2.6.2.0 image:
both the contextual frame-lock signature and the fullscreen 60 Hz signature have exactly one
match. Actual frame pacing still requires an offline game launch. If a game update changes the
signatures, `UnlockTheFps.log` will report that the pattern could not be found instead of writing
to an uncertain address.

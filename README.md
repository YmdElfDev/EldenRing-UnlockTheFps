# UnlockTheFps

`UnlockTheFps.dll` is a 64-bit Rust native mod for Elden Ring and ModEngine3. It ports the
frame-time and fullscreen refresh-rate memory patches from
[`luca2040/EldenRingAutoFPSUnlocker`](https://github.com/luca2040/EldenRingAutoFPSUnlocker)
into the game process.

This branch is an exclusive-fullscreen experiment. It applies the patch synchronously in
ModEngine3's `before_game_main` phase so the game's first display-mode switch cannot force 60 Hz
before the patch is ready.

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
```

Use `./build.ps1 -NoDeploy` to build only.

After moving the source project elsewhere, pass the ModEngine3 directory explicitly:

```powershell
.\build.ps1 -ModEngineRoot "D:\Apps\ModEngine"
```

## ModEngine3 configuration

For the exclusive-fullscreen experiment, early loading and the named initializer are required:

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

```ini
[FRAMERATE]
target_framerate = 120
unlock_refresh_rate = 1
```

`target_framerate` accepts integer values from 10 through 1000. `unlock_refresh_rate` controls
the game's fullscreen 60 Hz constant and does not change the Windows desktop refresh rate.

## VSync limitation

This version intentionally does not edit NVIDIA or AMD driver profiles and does not install a
DXGI `Present` hook. Instead, it tests whether preventing the game's initial forced-60-Hz
fullscreen mode switch is sufficient. This is consistent with borderless mode already working
under the driver's "Use the 3D application setting" option: borderless mode keeps the desktop's
high refresh rate, while late-patched exclusive fullscreen can remain at 60 Hz.

If early synchronous patching still leaves exclusive fullscreen at 60 FPS, then the remaining
limit is genuinely in the fullscreen presentation path. A later branch would need a DXGI hook or
a separate game-side VSync signature.

All changes made by this DLL are in the current game process. Launching the official game without
ModEngine3 leaves the original frame limit and VSync behavior intact.

Do not use memory-patching mods with Easy Anti-Cheat or in the official online mode.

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

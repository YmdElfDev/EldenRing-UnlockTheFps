# UnlockTheFps

[English](README.md) | [简体中文](README.zh-CN.md)

This is the source repository for `UnlockTheFps`, a 64-bit Rust native mod that removes Elden
Ring's 60 FPS limit inside a ModEngine3-launched process. It also supports a configurable software
frame-rate cap, exclusive-fullscreen display-mode selection, and process-local fullscreen VSync
control without changing NVIDIA or AMD driver profiles.

Players looking for installation, configuration, troubleshooting, or uninstallation instructions
should use the [English release guide](packaging/release/README.md) or the
[Simplified Chinese release guide](packaging/release/README.zh-CN.md).

[Nexus Mods](https://www.nexusmods.com/eldenring/mods/10437) · [GitHub Releases](https://github.com/YmdElfDev/EldenRing-UnlockTheFps/releases)

In the player ZIP, open `UnlockTheFps.me3` from the extracted `UnlockTheFps/` folder. The quick guide is `README.txt`, settings are in `natives/UnlockTheFps.ini`, full guides are in `docs/`, and notices are in `licenses/`.

Upgrading an existing combined profile? Replace its DLL in place and keep both INIs. To use the new layout, move your saved INIs beside the DLL in `natives/` and update the single native path.

## Compatibility status

App 1.17.1 and 1.17.2 each have one match for the two frame-limit signatures and the refresh signature. Both complete regression contexts match the 1.17 samples byte for byte. The maintainer confirmed the FPS unlock in game on App 1.17.2 / Calibrations 1.17.3, including with The Convergence. Actual refresh rates and frame times were not measured in this test.

| Elden Ring | Executable file version | Result |
| --- | --- | --- |
| App Ver. 1.16.2 / Calibrations Ver. 1.16.1 | 2.6.2.0 | Supported |
| App Ver. 1.17 / Calibrations Ver. 1.17 | 2.7.0.0 | Supported by the same 0.4.3 DLL |

The two memory signatures still have one unique match each in App Ver. 1.17, and the relevant
machine-code blocks retain the same semantics as 1.16.2. Only their RVAs moved. The mod does not
read `regulation.bin` or other game-data archives, so its compatibility boundary follows the App
version rather than the Calibrations version. See the
[compatibility analysis](docs/compatibility.md) for evidence and test limits.

## Repository layout

```text
.
|-- .github/workflows/       CI and tagged-release automation
|-- docs/
|   |-- compatibility.md     Reverse-engineering compatibility record
|   `-- release/             Links to the player guides
|-- packaging/
|   |-- release/             Quick start and full guides shipped to players
|   `-- manifest.psd1        Shared deployment and release-package file list
|-- scripts/
|   `-- package.ps1          Reproducible package and checksum entry point
|-- src/                     Rust DLL source
|-- build.ps1                Developer build and optional local deployment
|-- RELEASE_NOTES.md         Notes for the current Cargo package version
|-- UnlockTheFps.ini         Runtime default configuration
`-- UnlockTheFps.zh-CN.ini   Translated configuration example
```

Compiled binaries are in `target/`. Player and source ZIPs and their checksums are in `dist/`.

## Runtime design

- `src/lib.rs` owns DLL initialization, the ModEngine3 initializer, configuration loading, and the
  ordering between the patch worker and game startup.
- `src/patch.rs` scans executable PE sections for unique contextual signatures and applies the
  frame-time and fullscreen-refresh patches.
- `src/dxgi.rs` captures DXGI factories and swap chains, maintains overlay-compatible shadow
  vtables, selects the closest supported exclusive-fullscreen mode, and controls fullscreen
  `Present` synchronization.
- `src/windows.rs` contains the minimal Win32 memory, module, thread, and atomic-pointer helpers.
- `src/config.rs` parses the INI and keeps compatibility with the 0.3.x
  `disable_fullscreen_vsync` key.

All memory and vtable changes are process-local. `DllMain` keeps loader-lock work minimal; file I/O,
signature scanning, and hook installation happen on the initialization worker.

## Build and checks

Use PowerShell, the Rust 1.100.1 release toolchain, MSVC x64 Build Tools and the Windows SDK. Run `./scripts/build.ps1` for the full local check. Archive verification uses Python 3.11+.

Requirements are 64-bit Windows, a stable Rust toolchain, and the
`x86_64-pc-windows-msvc` target.

```powershell
rustup target add x86_64-pc-windows-msvc
cargo fmt --all -- --check
cargo clippy --locked --all-targets --target x86_64-pc-windows-msvc -- -D warnings
cargo test --locked --target x86_64-pc-windows-msvc
.\build.ps1
```

`build.ps1` builds only unless a destination is explicitly supplied. To deploy beside a selected
`.me3` profile, pass the final mod directory:

```powershell
.\build.ps1 -DeployDirectory "$env:LOCALAPPDATA\garyttierney\me3\config\profiles\natives\UnlockTheFps"
```

Pass the directory that contains the DLL. For the new player package use its `natives/` subdirectory. A legacy installation can keep its original directory and both existing INIs. A standalone deployment generates a profile referencing the sibling DLL.

`-ModEngineRoot` remains available for the repository's legacy `mods/eldenring/UnlockTheFps`
layout, but new setups should use `-DeployDirectory` because ModEngine3 paths are relative to the
selected `.me3` profile.

## Build a release archive

```powershell
.\scripts\package.ps1
```

This command validates the Cargo version and `RELEASE_NOTES.md`, builds the locked release target,
stages a single `UnlockTheFps/` directory, and creates these files under `dist/`:

```text
UnlockTheFps-v<version>-win64.zip
UnlockTheFps-v<version>-win64.zip.sha256
UnlockTheFps-v<version>-source.zip
UnlockTheFps-v<version>-source.zip.sha256
```

Use `-NoBuild` only when the current release DLL has already been built and is known to be current.
GitHub's release workflow invokes the same script instead of maintaining a second package recipe.

## ModEngine3 integration contract

The supplied profile resolves its DLL from the package root. For a combined profile, adjust the path relative to that profile:

```toml
[[natives]]
enabled = true
load_early = true
initializer = { function = "unlock_the_fps_init" }
path = "natives/UnlockTheFps.dll"
```

The DLL resolves `UnlockTheFps.ini` and `UnlockTheFps.log` relative to its own module path. The
plain native configuration can load the DLL, but without the initializer it cannot guarantee that
the memory patches finish before the game continues.

## Compatibility work for a new game version

1. Scan every executable PE section and require exactly one match for each signature.
2. Compare enough surrounding instructions to establish that the patched operand has the same
   meaning; matching bytes alone are not sufficient evidence.
3. Add or update regression fixtures in `src/patch.rs` when the target context changes.
4. Run format, Clippy, and the full Windows-target test suite.
5. Request an offline runtime test for frame pacing, exclusive fullscreen, VSync on/off, and log
   output before describing a new version as fully tested.

Never commit game executables, decompiler projects, extracted proprietary assets, logs, or local
Nexus drafts.

## Branch history

The current mainline includes high-refresh exclusive-fullscreen VSync and the overlay-compatible
DXGI vtable work. Historical branches remain for comparison:

- `legacy/manual-driver-vsync-off`: the original memory-patch implementation.
- `legacy/process-local-vsync-off`: the first verified process-local fullscreen VSync-off hook.
- `experiment/dxgi-overlay-compat`: the overlay-safe DXGI hook experiment before it was prepared
  for release.

## Safety and license

This mod patches game-process memory. Do not use it with Easy Anti-Cheat or official matchmaking.
A changed or ambiguous signature is rejected rather than patched.

Starting with 0.4.4, the project is distributed under GPL-3.0-only. Attribution for adapted upstream work is in
`THIRD_PARTY_NOTICES.md`.

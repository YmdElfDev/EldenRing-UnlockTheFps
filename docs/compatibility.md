# Elden Ring compatibility record

[English](compatibility.md) | [简体中文](compatibility.zh-CN.md)

## Offline checks on 2026-11-28

App 1.17.1 and 1.17.2 each have one match for the two frame-limit signatures and the refresh signature. Both complete regression contexts match the 1.17 samples byte for byte. Display timing and frame pacing on these builds still need an in-game check.

## 0.4.3 on App 1.17

UnlockTheFps 0.4.3 is compatible with Elden Ring App Ver. 1.17 without rebuilding or changing the
DLL. Static signature scanning and Ghidra analysis found no change to either patched operation
compared with App Ver. 1.16.2. Normal use of the existing DLL has also shown no compatibility
regression.

This conclusion covers the code paths owned by UnlockTheFps. It does not claim that every other
native mod or overlay in the same process is compatible with a new game version.

## Compared images

| Game UI version | Calibrations | `eldenring.exe` file version | Result |
| --- | --- | --- | --- |
| App Ver. 1.16.2 | 1.16.1 | 2.6.2.0 | Reference version |
| App Ver. 1.17 | 1.17 | 2.7.0.0 | Compatible |

The analysis used offline backup images. The executables themselves and generated Ghidra projects
must remain outside Git.

## Signature and semantic checks

UnlockTheFps scans executable PE sections for two targets:

1. The frame-lock context that contains the `1 / 60` frame-time constant. The primary and fuzzy
   signatures resolve to the same operand.
2. The exclusive-fullscreen fallback refresh fraction whose numerator and denominator are
   `60 / 1`.

For both executable versions:

- each contextual signature has exactly one match in executable sections;
- the complete compared basic blocks are byte-for-byte identical;
- App Ver. 1.17 moves both targets forward by `0x1E00` RVA, which does not affect pattern scanning;
- Ghidra decompilation preserves the same control flow, object-field offsets, floating-point
  frame-time meaning, and DXGI refresh numerator/denominator meaning.

Regression tests in `src/patch.rs` keep the observed 1.16.2/1.17 instruction contexts and verify
that both frame-lock patterns address the same float and that the refresh signature addresses the
`60 / 1` fraction.

## Why Calibrations is not the compatibility boundary

The DLL inspects and patches executable code in `eldenring.exe`, imports DXGI functions, and hooks
process-local COM vtables. It does not parse `regulation.bin`, parameter tables, maps, scripts, or
other game-data archives. A Calibrations-only update therefore has no direct input into this mod.

An App update still requires review because it may change executable signatures, initialization
order, the game's DXGI usage, or object layout.

## DXGI and overlay compatibility

The DXGI hook is not tied to a fixed `eldenring.exe` RVA. It locates imports and installs shadow
vtables for the interfaces that are actually returned at runtime. Compatibility work in 0.4.1 and
0.4.3 covers overlays that hook before or after UnlockTheFps, later DXGI interface expansion,
truncated foreign shadow vtables, and implementations whose vtable begins at a committed memory
region boundary.

These paths have unit regression coverage, but runtime combinations with third-party overlays can
still vary. Do not run another FPS unlocker at the same time.

## Runtime test boundary

Static analysis can establish that the intended operands are still found and have unchanged
semantics. It cannot measure frame pacing or prove every fullscreen transition on a particular GPU,
driver, display, HDR setting, or overlay stack.

For a new App version, the recommended offline smoke matrix is:

- borderless/windowed with a target above 60 FPS;
- exclusive fullscreen with VSync enabled;
- exclusive fullscreen with VSync disabled;
- `fullscreen_refresh_rate = 0` and one explicit refresh request;
- inspection of `UnlockTheFps.log` for unique patches, captured DXGI objects, selected mode, and
  effective `SyncInterval`.

Do not test this memory-patching mod with Easy Anti-Cheat or official matchmaking.

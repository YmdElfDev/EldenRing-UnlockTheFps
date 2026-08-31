# UnlockTheFps 0.4.3

## Elden Ring 1.17 compatibility

- Verified that the existing 0.4.3 DLL remains compatible with Elden Ring App Ver. 1.17 /
  Calibrations Ver. 1.17; no binary or configuration change is required.
- Confirmed that both executable signatures remain unique and that the patched frame-time and
  fullscreen refresh-rate operations retain the same semantics as App Ver. 1.16.2.
- Added regression fixtures using the matching instruction contexts from both game versions.

## DXGI compatibility fix

- Fixed swap-chain hooking on DXGI implementations that place a COM vtable at the beginning of
  its memory region. The previous compatibility check rejected this valid layout, which left the
  presentation hooks inactive and could keep the game at 60 FPS.
- Added regression coverage for the affected memory layout and later DXGI interface expansion.
- Verified unlocked presentation on a 60 Hz display with fullscreen VSync disabled and on a
  cloud PC exposing a 120 Hz fullscreen mode with fullscreen VSync either enabled or disabled.

No configuration changes are required. Existing `UnlockTheFps.ini` files remain compatible.

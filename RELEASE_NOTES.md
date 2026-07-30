# UnlockTheFps 0.4.3

## DXGI compatibility fix

- Fixed swap-chain hooking on DXGI implementations that place a COM vtable at the beginning of
  its memory region. The previous compatibility check rejected this valid layout, which left the
  presentation hooks inactive and could keep the game at 60 FPS.
- Added regression coverage for the affected memory layout and later DXGI interface expansion.
- Verified unlocked presentation on a 60 Hz display with fullscreen VSync disabled and on a
  cloud PC exposing a 120 Hz fullscreen mode with fullscreen VSync either enabled or disabled.

No configuration changes are required. Existing `UnlockTheFps.ini` files remain compatible.

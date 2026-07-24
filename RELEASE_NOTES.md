# UnlockTheFps 0.4.1

## Compatibility fixes

- Fixed a startup crash when UnlockTheFps was loaded together with Boss Checklist Overlay.
- Reworked the DXGI factory and swap-chain hooks to coexist with overlays that hook DXGI before
  or after UnlockTheFps.
- Preserved the complete DXGI implementation vtable, including private entries used during COM
  object destruction. This prevents the startup crash that could also occur when the experimental
  compatibility build was loaded by itself.
- Added safeguards for third-party vtable replacements, interface expansion, and unsupported
  memory layouts.

No configuration changes are required. Existing `UnlockTheFps.ini` files remain compatible.

UnlockTheFps 0.4.0
=================

UnlockTheFps is a 64-bit native mod for Elden Ring and ModEngine3. It removes the
game's 60 FPS limit, provides a configurable frame-rate cap, and supports
high-refresh-rate VSync in exclusive fullscreen.

The mod does not change NVIDIA or AMD driver profiles. All changes are limited to
the current ModEngine3 game process. Starting the official game without ModEngine3
restores the original frame-rate and VSync behavior.


REQUIREMENTS
------------

- 64-bit Windows.
- Elden Ring.
- ModEngine3 with native DLL, load_early, and initializer support.
- Offline play. Do not use this memory-patching mod with Easy Anti-Cheat or in
  official online mode.


INSTALLATION
------------

1. Copy the UnlockTheFps folder to:

   mods\eldenring\UnlockTheFps

2. Confirm that the DLL is located at:

   mods\eldenring\UnlockTheFps\UnlockTheFps.dll

3. Add the following entry to the Elden Ring TOML profile used by ModEngine3:

   [[natives]]
   enabled = true
   load_early = true
   initializer = { function = "unlock_the_fps_init" }
   path = "mods/eldenring/UnlockTheFps/UnlockTheFps.dll"

4. Launch Elden Ring through ModEngine3.


CONFIGURATION
-------------

Edit UnlockTheFps.ini beside the DLL, then restart the game.

Default configuration:

   [FRAMERATE]
   target_framerate = 120
   unlock_refresh_rate = 1
   fullscreen_vsync = 1
   fullscreen_refresh_rate = 0

target_framerate
  The game's software frame-rate limit. Accepted values: 10 through 1000.

unlock_refresh_rate
  Removes Elden Ring's forced 60 Hz fullscreen value. The recommended value is 1.

fullscreen_vsync
  1 keeps VSync enabled in exclusive fullscreen.
  0 disables VSync only in the modded game process and may cause visible tearing.

fullscreen_refresh_rate
  0 uses target_framerate as the requested fullscreen refresh rate. A non-zero
  value requests a separate rate from 10 through 1000.

The requested refresh rate is not guaranteed to exist. The mod selects the mode
closest to the request from the modes advertised by DXGI for the current resolution
and pixel format. For example, if only 120 and 240 Hz are available, a request for
165 Hz selects 120 Hz. Fractional modes such as 119.88 and 240.016 Hz are valid.

The actual selected mode is recorded in UnlockTheFps.log. Look for a line similar to:

   selected 3840x2160 exclusive-fullscreen mode at 120.000 Hz via ResizeTarget
   (requested 165 Hz)

The software frame-rate limit and VSync ceiling are separate. If target_framerate
is 165 but the selected synchronized mode is 120 Hz, presentation is limited to at
most 120 FPS. Lower frame rates can still occur because of CPU, GPU, or game workload
limits.


COMPATIBILITY AND SAFETY
------------------------

- Do not use another FPS unlocker at the same time.
- Restart the game after editing the INI; settings are not hot-reloaded.
- Game updates may change memory signatures and require an updated DLL.
- This mod patches process memory. Do not use it with Easy Anti-Cheat or official
  online play.


UNINSTALLATION
--------------

Set the native entry to enabled = false or remove the UnlockTheFps native block from
the TOML profile, then delete the mods\eldenring\UnlockTheFps folder.


CREDITS AND LICENSE
-------------------

YmdElf: ModEngine3 DLL integration, configuration, DXGI fullscreen mode selection,
and high-refresh-rate VSync support.

Frame-rate and refresh-rate signature logic is adapted from Luca2040's
EldenRingAutoFPSUnlocker and uberhalit's EldenRingFpsUnlockAndMore.

Distributed under the MIT License. See LICENSE.md and THIRD_PARTY_NOTICES.md.

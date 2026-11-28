# UnlockTheFps 0.4.4

Distributes this version under GPL-3.0-only with the original MIT notices. Adds a ready-to-launch offline ME3 profile, corresponding source and build information. The maintainer confirmed the FPS unlock in game on App 1.17.2 / Calibrations 1.17.3, including with The Convergence. Actual refresh rates and frame times were not measured in this test.

Extract the entire UnlockTheFps/ folder and open UnlockTheFps.me3 with ModEngine3 for offline play. Edit natives/UnlockTheFps.ini. README.txt contains the bilingual quick start, docs/ contains the full guides, and licenses/ contains the notices.

To upgrade an existing installation, replace its DLL in place and keep your INI. To adopt natives/, move both saved INIs beside the new DLL and update the existing native entry in your combined profile.

The runtime and source ZIPs each have a SHA-256 sidecar. docs/BUILD_INFO.json in the runtime ZIP identifies the source revision and the DLL hash.

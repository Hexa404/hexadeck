# HEXADECK — Fast Neo-Pop Rust Launcher for RetroPie Handhelds

HEXADECK (`comic_launcher`) is a lightweight, zero-in-game-RAM game launcher and boot selector written in Rust for Raspberry Pi Zero 2 W handhelds running RetroPie (compatible with both PAL Composite TV-out and HDMI displays).

## Key Features
- **Zero In-Game RAM Footprint:** Unloads completely before launching emulators, freeing ~100+ MB RAM on 512 MB devices compared to staying resident.
- **Single-Process Boot Selector:** 4-second interactive countdown to choose **HEXADECK OS** or **EmulationStation**, preloading ROM lists cleanly in the background.
- **Flicker-Free Rendering:** Hardware VSYNC-locked Broadcom EGL + GLES2 (`libbrcmEGL.so` / `libbrcmGLESv2.so`) with automatic fallback to DispmanX and scaled `/dev/fb0` (supports PAL composite and 720p/1080p HDMI).
- **100% Shared RetroPie Library:** Reads `/etc/emulationstation/es_systems.cfg`, `gamelist.xml`, boxart images, and ROM folders directly—plus favorite toggling (`[X]`).
- **Built-in Setup Overlay (`[START]`):** Live screen preset/offset calibration (`es_match`, `fit_16_9`, `full_pal`, `custom`), ALSA/Bluetooth TWS audio sync, master volume, PWM idle-mute toggle, and safe reboot/shutdown.
- **Original Open-Source Assets:** Uses procedural Neo-Pop graphics, built-in synthesized PCM WAV click effects, and SIL Open Font License fonts (`Bangers` & `Cabin-Bold`).

## Build
### Native (Raspberry Pi / Linux)
```bash
cargo build --release
```

### Self-Test Render Preview (PC / Linux)
```bash
cargo run -- --self-test ./preview_out
```

## License & Credits
- Code: [MIT License](LICENSE)
- Fonts: `Bangers-Regular.ttf` and `Cabin-Bold.ttf` under the SIL Open Font License (`assets/fonts/`).

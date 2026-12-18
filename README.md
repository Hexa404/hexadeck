e# HEXADECK — Lightweight RetroPie Launcher & Fast EmulationStation Alternative (Rust)

> **Lightweight RetroPie frontend and game launcher for Raspberry Pi Zero 2 W and low-RAM SBC handhelds.** Built in pure Rust with hardware-VSYNC Broadcom EGL / DispmanX rendering, shared EmulationStation ROM/boxart metadata, and **0 MB in-game RAM overhead**.

## Overview & Purpose
**HEXADECK** (`hexadeck`) is a standalone, ultra-lightweight RetroPie launcher and dual-boot frontend written in Rust specifically for low-RAM single-board computers like the **Raspberry Pi Zero 2 W**, **Raspberry Pi 3/4**, and DIY RetroPie pocket consoles. If you are looking for a **lightweight EmulationStation alternative** that keeps N64, Dreamcast, PlayStation 1 (PS1), PSP, and arcade ports running smoothly without a resident ~100 MB GUI stealing memory, HEXADECK exits completely before launching every emulator (`exit 42`) while sharing 100% of your existing RetroPie ROM folders, `gamelist.xml`, and scraped boxart.

## Why Choose HEXADECK vs EmulationStation?

| Feature | EmulationStation | HEXADECK (Rust) |
| :--- | :--- | :--- |
| **In-Game RAM Overhead** | Remains resident in background | **0 MB** (exits cleanly before emulator launch) |
| **Pi Zero 2 W Responsiveness** | Heavy OpenGL/SDL UI redraws | Instant hardware-VSYNC EGL/GLES2 + background ROM preloading |
| **ROM & Boxart Sharing** | Reads `es_systems.cfg` + `gamelist.xml` | **100% shared** (zero duplicate ROMs; switch anytime via Boot Selector) |
| **Composite TV-Out & HDMI** | Manual config edits | Built-in live `[START]` display calibration (`Auto / Match ES`, `Fit 16:9`, `PAL`) |
| **GPIO Input Reliability** | Shared TTY | Exclusive `EVIOCGRAB` lock (zero stray keystrokes flashing in console) |

## Screenshots

| Boot Selector | System Deck | Game Library |
| :---: | :---: | :---: |
| ![HEXADECK lightweight RetroPie launcher dual boot selector](docs/screenshots/01_boot_selector.png) | ![HEXADECK RetroPie EmulationStation alternative console deck](docs/screenshots/02_console_deck.png) | ![HEXADECK Raspberry Pi game library with watermark art](docs/screenshots/03_game_library.png) |

| Setup — General | Setup — Screen Calibration | Setup — Audio Control |
| :---: | :---: | :---: |
| ![HEXADECK setup overlay general menu](docs/screenshots/04_setup_general.png) | ![HEXADECK live Composite and HDMI screen calibration](docs/screenshots/05_setup_screen.png) | ![HEXADECK ALSA speaker and Bluetooth TWS audio control](docs/screenshots/06_setup_audio.png) |

## Key Advantages
- **Maximum In-Game RAM (`0 MB` Launcher Overhead):** Unlike conventional frontends that stay resident in memory (~100+ MB on 512 MB devices), HEXADECK completely exits right before launching any emulator (`exit 42`), giving demanding consoles like N64, Dreamcast, and PS1 full breathing room.
- **Zero-Flicker Hardware VSYNC Rendering:** Uses native Broadcom EGL + GLES2 (`libbrcmEGL.so` / `libbrcmGLESv2.so`) with double/triple-buffered VSYNC swaps, plus automatic fallbacks to DispmanX and scaled `/dev/fb0`—working out of the box on both **PAL Composite TV-out** and **720p/1080p HDMI** displays.
- **Instant Responsiveness & Preloading:** Single-process Boot Selector preloads your entire RetroPie library on a background thread during the 4-second boot countdown, with non-blocking boxart decoding, cached system backdrops, and exclusive `EVIOCGRAB` GPIO input handling (zero stray terminal keystrokes).
- **100% Original & Open-Source Safe:** Features a custom Neo-Pop visual identity, procedural hardware/console motifs, dynamically showcased favorite/top-played games, built-in synthesized PCM audio effects, and SIL Open Font License typography (`Bangers` & `Cabin-Bold`).

## Key Features
- **Zero In-Game RAM Footprint:** Unloads completely before launching emulators, freeing ~100+ MB RAM on 512 MB devices compared to staying resident.
- **Single-Process Boot Selector:** 4-second interactive countdown to choose **HEXADECK OS** or **EmulationStation**, preloading ROM lists cleanly in the background.
- **Flicker-Free Rendering:** Hardware VSYNC-locked Broadcom EGL + GLES2 (`libbrcmEGL.so` / `libbrcmGLESv2.so`) with automatic fallback to DispmanX and scaled `/dev/fb0` (supports PAL composite and 720p/1080p HDMI).
- **Featured Console Highlights:** Automatically previews top/favorite games with live boxart thumbnails or procedural media cards right on the Home Deck.
- **100% Shared RetroPie Library:** Reads `/etc/emulationstation/es_systems.cfg`, `gamelist.xml`, boxart images, and ROM folders directly—plus favorite toggling (`[X]`).
- **Built-in Setup Overlay (`[START]`):** Live screen calibration (`Auto / Match ES`, `Fit 16:9 (HDMI)`, `Full PAL`, `Custom`), ALSA/Bluetooth TWS audio sync, master volume, PWM idle-mute toggle, and safe reboot/shutdown.
- **Original Open-Source Assets:** Procedural Neo-Pop graphics, built-in synthesized PCM WAV click effects, and SIL Open Font License fonts (`Bangers` & `Cabin-Bold`).

---

## Ready-to-Use Install on Raspberry Pi / RetroPie (No Compiling Required)

You do **not** need Rust, compilers, or a PC to use HEXADECK on your Raspberry Pi:

- **Method 1 — 1-Command Prebuilt Installer (Recommended):**
  ```bash
  git clone https://github.com/Hexa404/hexadeck.git && cd hexadeck && bash install.sh
  ```
  `install.sh` checks [`requirements-os.txt`](requirements-os.txt), **skips packages you already have**, copies the prebuilt ARMv7 binary (`bin/hexadeck`) to `/opt/hexadeck/hexadeck`, creates `run_hexadeck.sh`, and backs up `/opt/retropie/configs/all/autostart.sh` before enabling the boot selector. *(Pass `--no-autostart` to skip `autostart.sh`.)*

- **Method 2 — Direct Binary Download (Without `git`):**
  **[Download `hexadeck` (ARMv7 Raspberry Pi)](https://github.com/Hexa404/hexadeck/raw/main/bin/hexadeck)** (`1.71 MB`), or download directly on your Pi:
  ```bash
  sudo mkdir -p /opt/hexadeck && sudo curl -fSL https://github.com/Hexa404/hexadeck/raw/main/bin/hexadeck -o /opt/hexadeck/hexadeck && sudo chmod +x /opt/hexadeck/hexadeck
  ```
  Then create `/opt/hexadeck/run_hexadeck.sh` and enable it in `autostart.sh` as shown below.

---

## Learn & Build from Source (For Developers)

> **Raspberry Pi Zero 2 W Build Note:** Compiling Rust directly on a 512 MB Pi Zero 2 W takes a long time and can run out of RAM during `LTO` linking unless swap is enabled with `CARGO_BUILD_JOBS=1`. For development, we recommend **cross-compiling on a PC** (`armv7-unknown-linux-gnueabihf` via `cross` / `zig`) and copying `hexadeck` to `/opt/hexadeck/`, or building natively on a Pi 3/4.

- **One-Command Build + Deploy:** `bash install.sh --build`
- **Dependencies Only (Rust + OS packages):** `bash install.sh --deps-only`

### Manual Build & Setup (Raspberry Pi / RetroPie)

### 1. Build the Binary
**Option A — Build directly on Raspberry Pi:**
```bash
git clone https://github.com/Hexa404/hexadeck.git
cd hexadeck
cargo build --release
```

**Option B — Cross-compile from PC (`armv7-unknown-linux-gnueabihf`):**
```bash
cargo build --release --target armv7-unknown-linux-gnueabihf
```

### 2. Install Binary & Wrapper Script
Copy the compiled binary to `/opt/hexadeck/`:
```bash
sudo mkdir -p /opt/hexadeck
sudo cp target/release/hexadeck /opt/hexadeck/hexadeck
sudo chmod +x /opt/hexadeck/hexadeck
```

Create `/opt/hexadeck/run_hexadeck.sh`:
```bash
#!/bin/bash
export HOME=/home/pi
tput civis 2>/dev/null || true
stty -echo 2>/dev/null || true

first_boot=1
mode="hexadeck"

while true; do
    if [ "$mode" = "es" ]; then
        stty echo 2>/dev/null || true
        tput cnorm 2>/dev/null || true
        emulationstation
        stty -echo 2>/dev/null || true
        tput civis 2>/dev/null || true
        if [ -f /tmp/switch_to_hexadeck ]; then
            rm -f /tmp/switch_to_hexadeck
            mode="hexadeck"
            continue
        fi
        break
    fi

    rm -f /tmp/hexadeck_next_cmd
    if [ "$first_boot" -eq 1 ]; then
        first_boot=0
        /opt/hexadeck/hexadeck --boot-and-run
    else
        /opt/hexadeck/hexadeck
    fi
    rc=$?

    if [ "$rc" -eq 42 ] && [ -s /tmp/hexadeck_next_cmd ]; then
        cmd=$(cat /tmp/hexadeck_next_cmd)
        rm -f /tmp/hexadeck_next_cmd
        stty echo 2>/dev/null || true
        eval "$cmd"
        stty -echo 2>/dev/null || true
        clear 2>/dev/null || true
        continue
    elif [ "$rc" -eq 11 ]; then
        mode="es"
        continue
    elif [ "$rc" -eq 50 ]; then
        sudo reboot
        break
    elif [ "$rc" -eq 51 ]; then
        sudo poweroff
        break
    else
        break
    fi
done

stty echo 2>/dev/null || true
tput cnorm 2>/dev/null || true
```
Make it executable:
```bash
sudo chmod +x /opt/hexadeck/run_hexadeck.sh
```

### 3. Enable on Boot (RetroPie Autostart)
Replace or update `/opt/retropie/configs/all/autostart.sh`:
```bash
echo '/opt/hexadeck/run_hexadeck.sh #auto' | sudo tee /opt/retropie/configs/all/autostart.sh
```
Reboot the Raspberry Pi (`sudo reboot`). You will immediately see the **HEXADECK Boot Selector**.

### 4. Display Compatibility (Composite & HDMI)
- **Default (`es_match`):** Automatically scales `512x288` to match your active Raspberry Pi display output (both PAL Composite `678x542` and HDMI `1280x720` / `1920x1080`).
- **Adjust anytime:** Press `[START]` -> **SCREEN** (`L1`/`R1`) to switch between `Auto / Match ES`, `Fit 16:9 (HDMI)`, `Full PAL (720x576)`, or fine-tune offsets/size live (`~/.config/hexadeck/display.json`).

### 5. Self-Test Render Preview on PC
```bash
cargo run -- --self-test ./preview_out
```

---

## Controls
- **D-Pad / Analog Stick / Arrow Keys / `L1`/`R1` (`Q`/`W`/`PgUp`/`PgDn`):** Switch consoles (Home) or scroll games / settings
- **`A` (GPIO / Gamepad South / `Z` / `Space` / Keypad `Enter`):** Open console / Launch selected game / Confirm action
- **`B` (GPIO / Gamepad East / `X` / `Esc` / `Backspace`):** Back
- **`X` (Hold — GPIO / Gamepad North / `A` / `F` / `Delete`):** Toggle Favorite (`gamelist.xml`)
- **`Y` (GPIO / Gamepad West / `S`):** Toggle Favorites-only filter
- **`START` (`Enter` / `F1` / Gamepad Start):** Open **HEXADECK SETUP**

> **USB OTG Hot-Plug Support:** Plug-and-play USB gamepads (`BTN_GAMEPAD` / `BTN_JOYSTICK` / `ABS_HAT0*` / `ABS_X`/`ABS_Y`) and USB keyboards connected via OTG (`/dev/input/event0`–`event63`) work automatically alongside built-in GPIO buttons.

## Personal Configuration & Privacy
No personal Wi-Fi credentials, Bluetooth pairings, MAC addresses, or ROM files are included in this repository. Set up your own device settings locally:
- **Wi-Fi & Bluetooth:** Configure via RetroPie Menu (`WiFi` / `Bluetooth`) or `[START] HEXADECK SETUP -> GENERAL`.
- **Screen Calibration & Launcher Prefs:** Saved locally per user under `~/.config/hexadeck/display.json` and `~/.cache/hexadeck/config.json`.

## License & Credits
- Code: [MIT License](LICENSE)
- Fonts: `Bangers-Regular.ttf` and `Cabin-Bold.ttf` under the SIL Open Font License (`assets/fonts/`).

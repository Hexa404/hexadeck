# HEXADECK — Fast Neo-Pop Rust Launcher for RetroPie Handhelds

HEXADECK (`comic_launcher`) is a lightweight, zero-in-game-RAM game launcher and boot selector written in Rust for Raspberry Pi Zero 2 W handhelds running RetroPie (compatible with both PAL Composite TV-out and HDMI displays).

## Key Features
- **Zero In-Game RAM Footprint:** Unloads completely before launching emulators, freeing ~100+ MB RAM on 512 MB devices compared to staying resident.
- **Single-Process Boot Selector:** 4-second interactive countdown to choose **HEXADECK OS** or **EmulationStation**, preloading ROM lists cleanly in the background.
- **Flicker-Free Rendering:** Hardware VSYNC-locked Broadcom EGL + GLES2 (`libbrcmEGL.so` / `libbrcmGLESv2.so`) with automatic fallback to DispmanX and scaled `/dev/fb0` (supports PAL composite and 720p/1080p HDMI).
- **Featured Console Highlights:** Automatically previews top/favorite games with live boxart thumbnails or procedural media cards right on the Home Deck.
- **100% Shared RetroPie Library:** Reads `/etc/emulationstation/es_systems.cfg`, `gamelist.xml`, boxart images, and ROM folders directly—plus favorite toggling (`[X]`).
- **Built-in Setup Overlay (`[START]`):** Live screen calibration (`Auto / Match ES`, `Fit 16:9 (HDMI)`, `Full PAL`, `Custom`), ALSA/Bluetooth TWS audio sync, master volume, PWM idle-mute toggle, and safe reboot/shutdown.
- **Original Open-Source Assets:** Procedural Neo-Pop graphics, built-in synthesized PCM WAV click effects, and SIL Open Font License fonts (`Bangers` & `Cabin-Bold`).

---

## Installation (Raspberry Pi / RetroPie)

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
Copy the compiled binary to `/opt/comic_launcher/`:
```bash
sudo mkdir -p /opt/comic_launcher
sudo cp target/release/comic_launcher /opt/comic_launcher/comic_launcher
sudo chmod +x /opt/comic_launcher/comic_launcher
```

Create `/opt/comic_launcher/run_launcher.sh`:
```bash
#!/bin/bash
export HOME=/home/pi
tput civis 2>/dev/null || true
stty -echo 2>/dev/null || true

first_boot=1
mode="comic"

while true; do
    if [ "$mode" = "es" ]; then
        stty echo 2>/dev/null || true
        tput cnorm 2>/dev/null || true
        emulationstation
        stty -echo 2>/dev/null || true
        tput civis 2>/dev/null || true
        if [ -f /tmp/switch_to_comic ]; then
            rm -f /tmp/switch_to_comic
            mode="comic"
            continue
        fi
        break
    fi

    rm -f /tmp/comic_next_cmd
    if [ "$first_boot" -eq 1 ]; then
        first_boot=0
        /opt/comic_launcher/comic_launcher --boot-and-run
    else
        /opt/comic_launcher/comic_launcher
    fi
    rc=$?

    if [ "$rc" -eq 42 ] && [ -s /tmp/comic_next_cmd ]; then
        cmd=$(cat /tmp/comic_next_cmd)
        rm -f /tmp/comic_next_cmd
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
sudo chmod +x /opt/comic_launcher/run_launcher.sh
```

### 3. Enable on Boot (RetroPie Autostart)
Replace or update `/opt/retropie/configs/all/autostart.sh`:
```bash
echo '/opt/comic_launcher/run_launcher.sh #auto' | sudo tee /opt/retropie/configs/all/autostart.sh
```
Reboot the Raspberry Pi (`sudo reboot`). You will immediately see the **HEXADECK Boot Selector**.

### 4. Display Compatibility (Composite & HDMI)
- **Default (`es_match`):** Automatically scales `512x288` to match your active Raspberry Pi display output (both PAL Composite `678x542` and HDMI `1280x720` / `1920x1080`).
- **Adjust anytime:** Press `[START]` -> **LAYAR** (`L1`/`R1`) to switch between `Auto / Match ES`, `Fit 16:9 (HDMI)`, `Full PAL (720x576)`, or fine-tune offsets/size live (`~/.config/hexadeck/display.json`).

### 5. Self-Test Render Preview on PC
```bash
cargo run -- --self-test ./preview_out
```

---

## Controls
- **D-Pad / `L1`/`R1`:** Switch consoles (Home) or scroll games / settings
- **`A`:** Open console / Launch selected game / Confirm action
- **`B`:** Back
- **`X`:** Toggle Favorite (`gamelist.xml`)
- **`Y`:** Toggle Favorites-only filter
- **`START`:** Open **HEXADECK SETUP**

## License & Credits
- Code: [MIT License](LICENSE)
- Fonts: `Bangers-Regular.ttf` and `Cabin-Bold.ttf` under the SIL Open Font License (`assets/fonts/`).

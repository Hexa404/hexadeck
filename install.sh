#!/usr/bin/env bash
# Safe, idempotent one-command installer for HEXADECK (Raspberry Pi / RetroPie)
# Usage:
#   bash install.sh                # Check/install missing deps + build + deploy /opt/hexadeck
#   bash install.sh --deps-only    # Check/install missing deps only (skip build & deploy)
#   bash install.sh --no-autostart # Deploy binary & scripts without modifying autostart.sh

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REQ_FILE="$SCRIPT_DIR/requirements-os.txt"

DEPS_ONLY=0
NO_AUTOSTART=0

for arg in "$@"; do
    case "$arg" in
        --deps-only)    DEPS_ONLY=1 ;;
        --no-autostart) NO_AUTOSTART=1 ;;
        -h|--help)
            sed -n '2,6p' "$0" | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        *)
            echo "[ERROR] Unknown option: $arg" >&2
            exit 1
            ;;
    esac
done

echo "=== HEXADECK Installer (deps_only: $DEPS_ONLY) ==="

parse_req_sections() {
    local want_sections=("$@")
    local cur=""
    while IFS= read -r line || [[ -n "$line" ]]; do
        line="${line%%#*}"
        line="$(echo "$line" | xargs)"
        [[ -z "$line" ]] && continue
        if [[ "$line" =~ ^\[(.+)\]$ ]]; then
            cur="${BASH_REMATCH[1]}"
            continue
        fi
        for s in "${want_sections[@]}"; do
            if [[ "$cur" == "$s" ]]; then
                echo "$line"
                break
            fi
        done
    done < "$REQ_FILE"
}

install_missing_apt_pkgs() {
    if ! command -v dpkg >/dev/null 2>&1 || ! command -v apt-get >/dev/null 2>&1; then
        echo "[SKIP] Non-Debian OS; ensure alsa-utils, rfkill, wpasupplicant, and build tools are installed."
        return 0
    fi
    local missing=()
    local pkg
    for pkg in "$@"; do
        if dpkg -s "$pkg" >/dev/null 2>&1; then
            echo "[OK]   OS package already installed: $pkg (skipping)"
        else
            missing+=("$pkg")
        fi
    done
    if [[ ${#missing[@]} -eq 0 ]]; then
        echo "[OK]   All required OS packages are already present."
        return 0
    fi
    echo "[INFO] Installing missing OS packages (no existing packages upgraded): ${missing[*]}"
    sudo apt-get update -qq
    sudo apt-get install -y --no-install-recommends "${missing[@]}"
}

ensure_rust_toolchain() {
    if [[ -f "$HOME/.cargo/env" ]]; then
        # shellcheck disable=SC1090
        source "$HOME/.cargo/env"
    fi
    if command -v cargo >/dev/null 2>&1 && command -v rustc >/dev/null 2>&1; then
        echo "[OK]   Rust toolchain already installed: $(rustc --version) (skipping)"
        return 0
    fi
    echo "[INFO] Installing Rust toolchain via rustup (non-destructive user install)..."
    if ! command -v curl >/dev/null 2>&1; then
        sudo apt-get update -qq && sudo apt-get install -y --no-install-recommends curl ca-certificates
    fi
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --no-modify-path
    # shellcheck disable=SC1090
    source "$HOME/.cargo/env"
    echo "[OK]   Installed: $(rustc --version)"
}

mapfile -t PKGS < <(parse_req_sections "linux-build" "raspi-runtime")
install_missing_apt_pkgs "${PKGS[@]}"
ensure_rust_toolchain

if [[ "$DEPS_ONLY" -eq 1 ]]; then
    echo "=== Dependencies ready (--deps-only complete; skipped build & setup) ==="
    exit 0
fi

cd "$SCRIPT_DIR"
echo "[INFO] Building hexadeck (release)..."
cargo build --release

BIN_SRC="$SCRIPT_DIR/target/release/hexadeck"
if [[ ! -f "$BIN_SRC" ]]; then
    BIN_SRC="$(cargo metadata --format-version 1 --no-deps | python3 -c 'import sys,json; print(json.load(sys.stdin)["target_directory"])')/release/hexadeck"
fi

sudo mkdir -p /opt/hexadeck
if [[ -f /opt/hexadeck/hexadeck ]]; then
    sudo cp -a /opt/hexadeck/hexadeck "/opt/hexadeck/hexadeck.bak.$(date +%Y%m%d_%H%M%S)"
fi
sudo cp "$BIN_SRC" /opt/hexadeck/hexadeck
sudo chmod +x /opt/hexadeck/hexadeck
sudo chown -R "$(id -un):$(id -gn)" /opt/hexadeck

if [[ ! -f /opt/hexadeck/run_hexadeck.sh ]]; then
    cat > /opt/hexadeck/run_hexadeck.sh <<'EOF'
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
        stty echo 2>/dev/null || true
        tput cnorm 2>/dev/null || true
        sudo reboot
        break
    elif [ "$rc" -eq 51 ]; then
        stty echo 2>/dev/null || true
        tput cnorm 2>/dev/null || true
        sudo poweroff
        break
    else
        break
    fi
done

stty echo 2>/dev/null || true
tput cnorm 2>/dev/null || true
EOF
    chmod +x /opt/hexadeck/run_hexadeck.sh
    echo "[OK]   Created /opt/hexadeck/run_hexadeck.sh"
else
    echo "[OK]   /opt/hexadeck/run_hexadeck.sh already exists (skipping)"
fi

AUTOSTART="/opt/retropie/configs/all/autostart.sh"
if [[ "$NO_AUTOSTART" -eq 0 ]] && [[ -d "$(dirname "$AUTOSTART")" ]]; then
    if [[ -f "$AUTOSTART" ]] && grep -q "/opt/hexadeck/run_hexadeck.sh" "$AUTOSTART"; then
        echo "[OK]   HEXADECK already registered in $AUTOSTART (skipping)"
    else
        if [[ -f "$AUTOSTART" ]]; then
            sudo cp -a "$AUTOSTART" "${AUTOSTART}.bak.$(date +%Y%m%d_%H%M%S)"
        fi
        echo '/opt/hexadeck/run_hexadeck.sh #auto' | sudo tee "$AUTOSTART" >/dev/null
        echo "[OK]   Enabled HEXADECK in $AUTOSTART (backup saved)"
    fi
fi

echo "=== HEXADECK installed at /opt/hexadeck/hexadeck ==="

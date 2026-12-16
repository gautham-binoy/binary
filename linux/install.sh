#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_DIR="${HOME}/.local/bin"
APP_DIR="${HOME}/.local/share/applications"

echo "Building binary-linux (release)..."
cargo build --release --manifest-path "${SCRIPT_DIR}/Cargo.toml"

mkdir -p "${BIN_DIR}" "${APP_DIR}"
install -Dm755 "${SCRIPT_DIR}/target/release/binary-linux" "${BIN_DIR}/binary-linux"

sed "s|^Exec=binary-linux$|Exec=${BIN_DIR}/binary-linux|" \
  "${SCRIPT_DIR}/packaging/binary.desktop" > "${APP_DIR}/binary-host.desktop"
chmod 644 "${APP_DIR}/binary-host.desktop"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "${APP_DIR}" || true
fi
if command -v omarchy-refresh-applications >/dev/null 2>&1; then
  omarchy-refresh-applications || true
fi

echo ""
echo "Installed:"
echo "  Binary:  ${BIN_DIR}/binary-linux"
echo "  Desktop: ${APP_DIR}/binary-host.desktop"
echo ""
echo "Optional (for plug-and-play USB AOA without root):"
echo "  sudo cp \"${SCRIPT_DIR}/packaging/99-binary-aoa.rules\" /etc/udev/rules.d/"
echo "  sudo udevadm control --reload-rules && sudo udevadm trigger"

#!/usr/bin/env bash
# Build the GOP AppImage.
#
# Workaround: Tauri's bundled linuxdeploy-plugin-gtk.sh runs an unbounded
# `find /usr/lib` for libgdk_pixbuf-*.so*. On hosts with VMware Workstation /
# Player installed, that finds duplicate libraries nested in
# /usr/lib/vmware{,-installer}/... and linuxdeploy aborts on their unresolved
# dependencies (e.g. libcroco-0.6.so.3). This script prepends a tiny `find`
# shim that hides those VMware paths from every find call inside the bundler.
# It does not touch system files and is a no-op on hosts without VMware.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
shim_dir="$(mktemp -d "${TMPDIR:-/tmp}/gop-appimage-shim.XXXXXX")"
trap 'rm -rf "$shim_dir"' EXIT

cat > "$shim_dir/find" <<'PY'
#!/usr/bin/env python3
"""Run /usr/bin/find and hide duplicate libraries under /usr/lib/vmware*."""
import subprocess
import sys

proc = subprocess.run(["/usr/bin/find", *sys.argv[1:]], stdout=subprocess.PIPE)
data = proc.stdout
sep = b"\0" if b"\0" in data else b"\n"
parts = data.split(sep) if data else []
parts = [p for p in parts if b"/usr/lib/vmware" not in p]
sys.stdout.buffer.write(sep.join(parts))
sys.exit(proc.returncode)
PY
chmod +x "$shim_dir/find"

export PATH="$shim_dir:$HOME/.cargo/bin:$HOME/.bun/bin:$PATH"
cd "$repo_root/apps/desktop"
bun run tauri build --bundles appimage "$@"

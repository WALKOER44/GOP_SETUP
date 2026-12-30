#!/usr/bin/env bash
# GOP Portable launcher (Linux reference implementation).
#
# Keeps GOP data (reports, plugins, cache) inside the portable directory by
# exporting GOP_DATA_DIR before starting the desktop binary. It installs no
# service, scheduled task, startup entry, or launch agent, and it does not
# bypass noexec mounts or OS permission prompts.
#
# Usage:
#   ./gop-portable.sh [--bin PATH] [--data-dir DIR] [--] [app args...]

set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
BIN=""
DATA_DIR="${GOP_DATA_DIR:-$SCRIPT_DIR/data}"

usage() {
  cat <<'EOF'
GOP Portable launcher

  --bin PATH        Path to the gop-desktop binary
  --data-dir DIR    Portable data directory (default: ./data beside this script)
  -h, --help        Show this help

Environment:
  GOP_BINARY        Alternative way to point at the binary
  GOP_DATA_DIR      Default data directory override

After the app exits the launcher calls sync(1) and reports whether it is safe
to eject the drive. GOP never unmounts media automatically.
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --bin)
      [[ $# -ge 2 ]] || { echo "error: --bin requires a path" >&2; exit 2; }
      BIN="$2"
      shift 2
      ;;
    --data-dir)
      [[ $# -ge 2 ]] || { echo "error: --data-dir requires a path" >&2; exit 2; }
      DATA_DIR="$2"
      shift 2
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    --)
      shift
      break
      ;;
    *)
      echo "error: unknown option '$1' (use --help)" >&2
      exit 2
      ;;
  esac
done

OS="$(uname -s)"
ARCH="$(uname -m)"
case "$OS" in
  Linux) ;;
  *)
    echo "Unsupported: GOP Portable for this build targets Linux; detected $OS ($ARCH)." >&2
    exit 3
    ;;
esac

if [[ -z "$BIN" ]]; then
  BIN="${GOP_BINARY:-}"
fi
if [[ -z "$BIN" ]]; then
  if [[ -x "$SCRIPT_DIR/gop-desktop" ]]; then
    BIN="$SCRIPT_DIR/gop-desktop"
  elif [[ -x "$SCRIPT_DIR/../target/release/gop-desktop" ]]; then
    BIN="$SCRIPT_DIR/../target/release/gop-desktop"
  fi
fi
if [[ -z "$BIN" || ! -x "$BIN" ]]; then
  echo "error: gop-desktop binary not found. Use --bin PATH or GOP_BINARY." >&2
  exit 4
fi

if ! mkdir -p "$DATA_DIR" 2>/dev/null; then
  echo "Permission Required: cannot create portable data directory '$DATA_DIR'." >&2
  exit 5
fi
DATA_DIR="$(cd -- "$DATA_DIR" && pwd)"
if [[ ! -w "$DATA_DIR" ]]; then
  echo "Permission Required: portable data directory '$DATA_DIR' is not writable." >&2
  exit 5
fi

if command -v findmnt >/dev/null 2>&1; then
  MOUNT_OPTS="$(findmnt -no OPTIONS -T "$DATA_DIR" 2>/dev/null || true)"
  if [[ ",$MOUNT_OPTS," == *",noexec,"* ]]; then
    echo "note: $DATA_DIR is on a noexec mount; GOP does not bypass mount policy." >&2
  fi
fi

export GOP_DATA_DIR="$DATA_DIR"
echo "GOP Portable · Linux $ARCH"
echo "Binary : $BIN"
echo "Data   : $DATA_DIR (reports, plugins, cache stay here)"

set +e
"$BIN" "$@"
STATUS=$?
set -e

sync || true
echo "Data flushed to $DATA_DIR (exit code $STATUS)."
echo "You can now eject the portable drive safely; GOP does not unmount it for you."
exit "$STATUS"

#!/usr/bin/env python3
"""GOP Universal Setup bootstrapper (Linux reference implementation).

The bootstrapper refuses to download or install anything until a signed release
manifest and a trusted public key are explicitly supplied:

    ./gop-setup.py --manifest https://.../manifest.json \
        --signature https://.../manifest.json.sig \
        --pubkey /path/to/gop-release-pub.pem

Behaviour:
  * Detects OS, distro, and CPU architecture and selects a matching artifact.
  * Verifies the manifest signature with OpenSSL before trusting its contents.
  * Shows the download source, size, checksum, and install directory, then
    asks for explicit confirmation unless --yes is passed.
  * Verifies the artifact SHA-256 before installing atomically.
  * Never uses sudo/root; unwritable targets report "Permission Required".
  * Supports --uninstall to remove only files recorded in the install receipt.
  * Default build ships no manifest URL or key: running without arguments
    exits with an honest "not configured" error.
"""

from __future__ import annotations

import argparse
import datetime as dt
import hashlib
import json
import os
import platform
import shutil
import subprocess
import sys
import tempfile
import urllib.parse
import urllib.request
from pathlib import Path
from typing import Any, NoReturn

MAX_MANIFEST_BYTES = 1024 * 1024
MAX_ARTIFACT_BYTES = 512 * 1024 * 1024
BINARY_NAME = "gop-desktop"
RECEIPT_NAME = "install-receipt.json"
SUPPORTED_OS = "linux"


def detect_os() -> str:
    return platform.system().lower()


def detect_arch() -> str:
    machine = platform.machine().lower()
    mapping = {
        "x86_64": "x86_64",
        "amd64": "x86_64",
        "aarch64": "aarch64",
        "arm64": "aarch64",
    }
    return mapping.get(machine, machine or "unknown")


def distro_name() -> str:
    try:
        for line in Path("/etc/os-release").read_text(encoding="utf-8").splitlines():
            if line.startswith("PRETTY_NAME="):
                return line.split("=", 1)[1].strip().strip('"')
    except OSError:
        pass
    return "Unknown Linux distribution"


def fail(message: str, code: int = 1) -> NoReturn:
    print(f"error: {message}", file=sys.stderr)
    raise SystemExit(code)


def is_loopback(url: str) -> bool:
    host = (urllib.parse.urlparse(url).hostname or "").lower()
    return host in {"localhost", "127.0.0.1", "::1"}


def validate_url(url: str) -> None:
    parsed = urllib.parse.urlparse(url)
    if parsed.scheme == "https":
        return
    if parsed.scheme == "http" and is_loopback(url):
        return
    fail(
        "refusing insecure or unsupported URL "
        f"'{url}': only https:// (or http:// on loopback for local tests) is allowed"
    )


def fetch_bytes(source: str, limit: int, label: str) -> bytes:
    """Fetches a path or URL with a hard upper bound on size."""
    if source.startswith(("http://", "https://")):
        validate_url(source)
        request = urllib.request.Request(
            source, headers={"User-Agent": "gop-setup/0.1"}
        )
        try:
            with urllib.request.urlopen(request, timeout=30) as response:
                data = response.read(limit + 1)
        except Exception as error:  # noqa: BLE001 - report any fetch failure clearly
            fail(f"could not download {label} from {source}: {error}")
        if len(data) > limit:
            fail(f"{label} exceeds the maximum allowed size ({limit} bytes)")
        return data
    path = Path(source)
    if not path.is_file():
        fail(f"{label} file not found: {source}")
    if path.stat().st_size > limit:
        fail(f"{label} exceeds the maximum allowed size ({limit} bytes)")
    return path.read_bytes()


def verify_signature(manifest: bytes, signature: bytes, pubkey_path: str) -> None:
    if shutil.which("openssl") is None:
        fail("openssl is required to verify the manifest signature", 6)
    key_path = Path(pubkey_path)
    if not key_path.is_file():
        fail(f"public key file not found: {pubkey_path}", 6)
    with tempfile.TemporaryDirectory(prefix="gop-setup-") as tmp:
        tmp_path = Path(tmp)
        manifest_file = tmp_path / "manifest.json"
        signature_file = tmp_path / "manifest.sig"
        manifest_file.write_bytes(manifest)
        signature_file.write_bytes(signature)
        result = subprocess.run(
            [
                "openssl",
                "dgst",
                "-sha256",
                "-verify",
                str(key_path),
                "-signature",
                str(signature_file),
                str(manifest_file),
            ],
            capture_output=True,
            text=True,
            check=False,
        )
        if result.returncode != 0 or "Verified OK" not in result.stdout:
            detail = (result.stderr or result.stdout).strip()
            fail(f"manifest signature verification failed: {detail}", 6)


def validate_manifest(manifest: Any) -> dict[str, Any]:
    if not isinstance(manifest, dict):
        fail("manifest must be a JSON object")
    version = manifest.get("version")
    artifacts = manifest.get("artifacts")
    if not isinstance(version, str) or not version.strip():
        fail("manifest is missing a string 'version'")
    if not isinstance(artifacts, list) or not artifacts:
        fail("manifest is missing a non-empty 'artifacts' list")
    return manifest


def select_artifact(
    manifest: dict[str, Any], os_name: str, arch: str
) -> dict[str, Any]:
    for artifact in manifest["artifacts"]:
        if not isinstance(artifact, dict):
            continue
        if artifact.get("os") == os_name and artifact.get("arch") == arch:
            for field in ("filename", "url", "sha256"):
                if not isinstance(artifact.get(field), str) or not artifact[field]:
                    fail(f"matching artifact is missing string field '{field}'")
            digest = artifact["sha256"].lower()
            if len(digest) != 64 or any(c not in "0123456789abcdef" for c in digest):
                fail("artifact sha256 must be a 64-character hex digest")
            return artifact
    fail(
        f"No artifact matches this machine ({os_name}/{arch}); "
        "this release manifest does not support it (Unsupported).",
        3,
    )


def download_artifact(source: str, destination: Path) -> None:
    """Streams artifact to disk with a size cap and SHA-256 calculation."""
    if source.startswith(("http://", "https://")):
        validate_url(source)
        request = urllib.request.Request(
            source, headers={"User-Agent": "gop-setup/0.1"}
        )
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                read_limited(response, destination)
        except SystemExit:
            raise
        except Exception as error:  # noqa: BLE001
            fail(f"download failed: {error}")
        return
    path = Path(source)
    if not path.is_file():
        fail(f"artifact file not found: {source}")
    with path.open("rb") as source_handle:
        read_limited(source_handle, destination)


def read_limited(stream: Any, destination: Path) -> None:
    total = 0
    with destination.open("wb") as out:
        while True:
            chunk = stream.read(1024 * 1024)
            if not chunk:
                break
            total += len(chunk)
            if total > MAX_ARTIFACT_BYTES:
                fail(f"artifact exceeds the maximum allowed size ({MAX_ARTIFACT_BYTES} bytes)")
            out.write(chunk)


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def install(artifact_path: Path, artifact: dict[str, Any], version: str, dest: Path) -> Path:
    try:
        dest.mkdir(parents=True, exist_ok=True)
    except PermissionError:
        fail(f"Permission Required: cannot create install directory {dest}", 5)
    if not os.access(dest, os.W_OK):
        fail(f"Permission Required: install directory {dest} is not writable", 5)

    binary_path = dest / BINARY_NAME
    staging = dest / f".{BINARY_NAME}.new"
    receipt = dest / RECEIPT_NAME
    try:
        shutil.copyfile(artifact_path, staging)
        os.chmod(staging, 0o755)
        os.replace(staging, binary_path)
        payload = {
            "version": version,
            "artifact": artifact.get("filename"),
            "sha256": artifact["sha256"].lower(),
            "source": artifact.get("url"),
            "installed_at": dt.datetime.now(dt.timezone.utc).isoformat(),
        }
        receipt.write_text(json.dumps(payload, indent=2) + "\n", encoding="utf-8")
    except PermissionError:
        staging.unlink(missing_ok=True)
        fail(f"Permission Required: cannot write to {dest}", 5)
    except OSError as error:
        staging.unlink(missing_ok=True)
        fail(f"install failed before replacing the previous version: {error}")
    return binary_path


def uninstall(dest: Path) -> int:
    binary_path = dest / BINARY_NAME
    receipt = dest / RECEIPT_NAME
    if not binary_path.exists() and not receipt.exists():
        print(f"Nothing to uninstall in {dest}.")
        return 0
    for target in (binary_path, receipt):
        try:
            target.unlink(missing_ok=True)
        except PermissionError:
            fail(f"Permission Required: cannot remove {target}", 5)
        except OSError as error:
            fail(f"could not remove {target}: {error}")
    print(f"Removed GOP binary and receipt from {dest}.")
    print("GOP never touched services, startup entries, or files outside this install directory.")
    return 0


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="GOP Universal Setup bootstrapper (Linux reference implementation)"
    )
    parser.add_argument("--manifest", help="Manifest path or https URL")
    parser.add_argument("--signature", help="Detached manifest signature path or https URL")
    parser.add_argument("--pubkey", help="Trusted release public key (PEM)")
    parser.add_argument(
        "--install-dir",
        default=str(Path.home() / ".local/opt/gop"),
        help="Installation directory (default: ~/.local/opt/gop)",
    )
    parser.add_argument(
        "--yes",
        action="store_true",
        help="Skip the interactive confirmation prompt (verification still runs)",
    )
    parser.add_argument(
        "--uninstall",
        action="store_true",
        help="Remove the installed binary and receipt from --install-dir",
    )
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    dest = Path(args.install_dir).expanduser()

    if args.uninstall:
        return uninstall(dest)

    if not (args.manifest and args.signature and args.pubkey):
        print(
            "GOP Universal Setup is not configured in this build.\n"
            "No signed release manifest or trusted public key ships with this repository, so the\n"
            "bootstrapper refuses to download or install anything.\n\n"
            "To enable it, supply --manifest, --signature, and --pubkey (or use --uninstall).",
            file=sys.stderr,
        )
        return 2

    os_name = detect_os()
    arch = detect_arch()
    if os_name != SUPPORTED_OS:
        print(
            f"Unsupported: this reference bootstrapper targets Linux; detected "
            f"{platform.system()} ({arch}). No download performed.",
            file=sys.stderr,
        )
        return 3

    manifest_bytes = fetch_bytes(args.manifest, MAX_MANIFEST_BYTES, "manifest")
    signature_bytes = fetch_bytes(args.signature, MAX_MANIFEST_BYTES, "signature")
    verify_signature(manifest_bytes, signature_bytes, args.pubkey)
    try:
        manifest = json.loads(manifest_bytes.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError) as error:
        fail(f"manifest is not valid JSON: {error}")
    manifest = validate_manifest(manifest)
    artifact = select_artifact(manifest, os_name, arch)

    print("GOP Universal Setup")
    print(f"  OS / distro : {distro_name()} ({os_name})")
    print(f"  Architecture: {arch}")
    print(f"  Version     : {manifest['version']}")
    print(f"  Artifact    : {artifact['filename']}")
    print(f"  Source      : {artifact['url']}")
    print(f"  SHA-256     : {artifact['sha256']}")
    print(f"  Install to  : {dest}")
    print("  Signature   : verified with provided public key")

    if not args.yes:
        answer = input("Type INSTALL to download and install, anything else cancels: ")
        if answer.strip() != "INSTALL":
            print("Cancelled; nothing was downloaded.")
            return 0

    with tempfile.TemporaryDirectory(prefix="gop-setup-") as tmp:
        artifact_path = Path(tmp) / "artifact.bin"
        print(f"Downloading {artifact['filename']}…")
        download_artifact(artifact["url"], artifact_path)
        actual = sha256_file(artifact_path)
        if actual.lower() != artifact["sha256"].lower():
            fail(
                "checksum mismatch: downloaded file does not match the signed manifest; "
                "installation aborted",
                4,
            )
        print(f"Checksum verified: {actual}")
        binary_path = install(artifact_path, artifact, manifest["version"], dest)

    print(f"Installed {manifest['version']} to {binary_path}")
    print("Run it directly or use scripts/gop-portable.sh for portable mode.")
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except KeyboardInterrupt:
        print("\nInterrupted; nothing was installed.", file=sys.stderr)
        raise SystemExit(130)

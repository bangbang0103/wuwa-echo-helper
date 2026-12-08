from __future__ import annotations

import json
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

REQUIRED_FILES = [
    "index.html",
    "package.json",
    "package-lock.json",
    "src/main.tsx",
    "tsconfig.json",
    "vite.config.ts",
    "src-tauri/Cargo.toml",
    "src-tauri/Cargo.lock",
    "src-tauri/build.rs",
    "src-tauri/tauri.conf.json",
    "src-tauri/src/main.rs",
    "src-tauri/src/lib.rs",
    "src-tauri/capabilities/default.json",
    "src-tauri/icons/icon.ico",
    "src-tauri/icons/icon.png",
]

LEGACY_PATHS = [
    "Cargo.toml",
    "Cargo.lock",
    "build.rs",
    "tauri.conf.json",
    "src/main.rs",
    "src/lib.rs",
    "ui",
]


def fail(message: str) -> None:
    print(f"layout check failed: {message}", file=sys.stderr)
    raise SystemExit(1)


def main() -> None:
    for relative in REQUIRED_FILES:
        if not (ROOT / relative).is_file():
            fail(f"missing {relative}")

    for relative in LEGACY_PATHS:
        if (ROOT / relative).exists():
            fail(f"legacy path still exists: {relative}")

    package = json.loads((ROOT / "package.json").read_text(encoding="utf-8"))
    scripts = package.get("scripts", {})
    for command in ("dev", "build", "tauri"):
        if command not in scripts:
            fail(f"package.json is missing scripts.{command}")
    if "@tauri-apps/cli" not in package.get("devDependencies", {}):
        fail("package.json is missing @tauri-apps/cli")

    cargo = tomllib.loads((ROOT / "src-tauri/Cargo.toml").read_text(encoding="utf-8"))
    if cargo.get("lib", {}).get("path") != "src/lib.rs":
        fail("src-tauri/Cargo.toml has an unexpected library path")
    binaries = cargo.get("bin", [])
    if not any(binary.get("path") == "src/main.rs" for binary in binaries):
        fail("src-tauri/Cargo.toml has an unexpected binary path")

    config = json.loads((ROOT / "src-tauri/tauri.conf.json").read_text(encoding="utf-8"))
    build = config.get("build", {})
    expected_build = {
        "frontendDist": "../dist",
        "devUrl": "http://localhost:5173",
        "beforeDevCommand": "npm run dev",
        "beforeBuildCommand": "npm run build",
    }
    for key, expected in expected_build.items():
        if build.get(key) != expected:
            fail(f"tauri.conf.json build.{key} must be {expected!r}")

    print(f"Tauri layout OK: {len(REQUIRED_FILES)} required files, no legacy paths")


if __name__ == "__main__":
    main()

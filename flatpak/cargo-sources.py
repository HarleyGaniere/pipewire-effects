#!/usr/bin/env python3
"""Writes cargo-sources.json (crates.io packages from Cargo.lock) for an
offline flatpak-builder build. Run from the repository root after changing
dependencies:

    python3 flatpak/cargo-sources.py
"""
import json
import tomllib
from pathlib import Path

CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"
VENDOR = "cargo/vendor"

root = Path(__file__).resolve().parent.parent
lock = tomllib.loads((root / "Cargo.lock").read_text())

sources = []
for pkg in lock["package"]:
    src = pkg.get("source")
    if src is None:
        continue  # this project itself
    if src != CRATES_IO:
        raise SystemExit(f"unsupported source for {pkg['name']}: {src}")
    name, version, checksum = pkg["name"], pkg["version"], pkg["checksum"]
    dest = f"{VENDOR}/{name}-{version}"
    sources.append({
        "type": "archive",
        "archive-type": "tar-gzip",
        "url": f"https://static.crates.io/crates/{name}/{name}-{version}.crate",
        "sha256": checksum,
        "dest": dest,
    })
    sources.append({
        "type": "inline",
        "contents": json.dumps({"package": checksum, "files": {}}),
        "dest": dest,
        "dest-filename": ".cargo-checksum.json",
    })

sources.append({
    "type": "inline",
    "contents": (
        '[source.crates-io]\nreplace-with = "vendored-sources"\n\n'
        f'[source.vendored-sources]\ndirectory = "{VENDOR}"\n'
    ),
    "dest": "cargo",
    "dest-filename": "config.toml",
})

out = root / "flatpak" / "cargo-sources.json"
out.write_text(json.dumps(sources, indent=4) + "\n")
print(f"wrote {out} ({len(sources) // 2} crates)")

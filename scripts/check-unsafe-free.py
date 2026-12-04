#!/usr/bin/env python3
"""Handwritten unsafe Rust guard.

Audited native Windows FFI lives in explicitly allowlisted gui-core/CLI Windows
files; all other handwritten Rust source across the workspace is checked.
"""
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[1]
DESCRIPTION = "handwritten unsafe Rust"
failures: list[str] = []

NATIVE_FFI_ALLOWLIST = {
    Path("gui-core/src/windows/acl.rs"),
    Path("gui-core/src/windows/files.rs"),
    Path("cli/src/windows.rs"),
}

for crate in ("core", "cli", "gui-core", "src-tauri"):
    src_dir = ROOT / crate / "src"
    if not src_dir.exists():
        continue
    for source in src_dir.rglob("*.rs"):
        if source.relative_to(ROOT) in NATIVE_FFI_ALLOWLIST:
            continue
        text = source.read_text(encoding="utf-8")
        for number, line in enumerate(text.splitlines(), start=1):
            if re.search(r"\bunsafe\b", line) and not line.lstrip().startswith("//"):
                failures.append(f"{source.relative_to(ROOT)}:{number}: {line.strip()}")

if failures:
    print(f"{DESCRIPTION} detected:")
    for failure in failures:
        print(f"  {failure}")
    sys.exit(1)
print("Unsafe boundary verified: explicitly audited native platform modules only")

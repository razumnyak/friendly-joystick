#!/usr/bin/env python3
"""Check direct UI translation keys. Dynamic labels need separate tests."""
from pathlib import Path
import collections
import re
import sys

root = Path(__file__).resolve().parents[1] / "crates" / "joy-desktop" / "src"
locale = (root / "locale.rs").read_text(encoding="utf-8")
keys = re.findall(r'"([^"\n]*)"\s*=>', locale)
duplicates = sorted(key for key, count in collections.Counter(keys).items() if count > 1)
missing = {}
for path in sorted(root.glob("*.rs")):
    if path.name == "locale.rs":
        continue
    direct = set(re.findall(r'\btr\("([^"\n]*)"\)', path.read_text(encoding="utf-8")))
    if direct - set(keys):
        missing[path.name] = sorted(direct - set(keys))
if duplicates:
    print("Duplicate keys:", duplicates)
for name, values in missing.items():
    print(f"{name}: missing {values}")
if duplicates or missing:
    sys.exit(1)
print(f"{len(keys)} translation keys. All direct tr calls covered.")

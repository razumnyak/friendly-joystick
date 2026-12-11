#!/usr/bin/env python3
"""List outstanding acceptance items. This script cannot certify recorded evidence."""
import argparse
import json
from pathlib import Path
import re
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[1]
CHECK = re.compile(r"^\s*-\s+\[([ xX])\]\s+(.+)$")


def audit(root: Path) -> dict:
    version = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]["package"]["version"]
    files = sorted((root / "roadmaps").glob("[01].*.md")) + [root / "docs/acceptance.md"]
    open_items = []
    total = checked = 0
    for file in files:
        if not file.is_file():
            continue
        for number, line in enumerate(file.read_text(encoding="utf-8").splitlines(), 1):
            match = CHECK.match(line)
            if not match:
                continue
            total += 1
            if match.group(1).lower() == "x":
                checked += 1
            else:
                open_items.append({"file": file.relative_to(root).as_posix(), "line": number, "item": match.group(2)})
    blockers = []
    if not (root / "Cargo.lock").is_file():
        blockers.append("Cargo.lock is missing")
    if version != "1.0.0":
        blockers.append("Workspace is not version 1.0.0")
    for required in ("roadmaps/1.0.0.md", "docs/acceptance.md", f"roadmaps/{version}.md"):
        if not (root / required).is_file():
            blockers.append(f"Missing {required}")
    if not total:
        blockers.append("No checklist items found")
    return {"version": version, "checklist_items": total, "checked": checked, "open": len(open_items),
            "blockers": blockers, "open_items": open_items,
            "record_gate_passed": not blockers and not open_items,
            "limits": "Only checks recorded Markdown and lockfile presence. Review evidence, native results, signatures and release scope separately."}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--require-ready", action="store_true", help="Return exit 1 if the recorded gate is open")
    parser.add_argument("--json", action="store_true", help="Print the complete report to stdout")
    args = parser.parse_args()
    result = audit(ROOT)
    if args.json:
        print(json.dumps(result, indent=2, ensure_ascii=False))
    else:
        print(f"Portable Joy {result['version']}: {result['checked']}/{result['checklist_items']} checklist items marked")
        for blocker in result["blockers"]:
            print(blocker)
        for item in result["open_items"]:
            print(f"{item['file']}:{item['line']}: {item['item']}")
        print(result["limits"])
    return int(args.require_ready and not result["record_gate_passed"])


if __name__ == "__main__":
    sys.exit(main())

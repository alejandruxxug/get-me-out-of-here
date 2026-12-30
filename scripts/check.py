#!/usr/bin/env python3
"""Checks the skills: a name, a description, and no broken links between files."""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
problems = []

for folder in sorted((ROOT / "skills").iterdir()):
    if not folder.is_dir():
        continue
    skill = folder / "SKILL.md"
    if not skill.exists():
        problems.append(f"{folder.name}: no SKILL.md")
        continue
    head = re.match(r"---\n(.*?)\n---\n", skill.read_text(encoding="utf-8"), re.S)
    fields = dict(re.findall(r"^(\w+): *(.+)$", head.group(1), re.M)) if head else {}
    if fields.get("name", "").strip("\"'") != folder.name:
        problems.append(f"{folder.name}: `name` should be {folder.name}")
    if not fields.get("description"):
        problems.append(f"{folder.name}: no description")

pages = [ROOT / "README.md", ROOT / "CONTRIBUTING.md", *(ROOT / "skills").rglob("*.md")]
for page in pages:
    text = re.sub(r"```.*?```|`[^`]*`", "", page.read_text(encoding="utf-8"), flags=re.S)
    links = re.findall(r"\]\(([^)\s]+)\)", text) + re.findall(r'(?:src|href)="([^"]+)"', text)
    for link in links:
        if re.match(r"[a-z]+:|#", link):
            continue
        if not (page.parent / link.split("#")[0]).exists():
            problems.append(f"{page.relative_to(ROOT)}: broken link {link}")

print("\n".join(problems) or "All good.")
sys.exit(bool(problems))

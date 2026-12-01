#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Build a release page: docs/release-template.md filled with one version's update log.

    python scripts/release_notes.py v1.1.0            -> docs/RELEASE_NOTES_v1.1.0.md
    python scripts/release_notes.py v1.1.0 --stdout   -> print it

The update log comes from CHANGELOG.md: the section `## v1.1.0 (date)`, its first paragraph as the
tagline, then `### Group` headings with `- **Title**: what it does.` lines. GitHub's release build
runs this for every tag, so every release page has the same introduction for new users and its own
update log at the bottom. Standard library only.
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REPO = "sebastiangoldschmidt13-boop/AimJuster"


def section(changelog: str, tag: str):
    """(date, tagline, [(group, [(title, text)])]) for the version, or None."""
    lines = changelog.splitlines()
    start = next((i for i, l in enumerate(lines) if re.match(rf"^## {re.escape(tag)}\b", l)), None)
    if start is None:
        return None
    m = re.match(r"^## \S+\s*\(([^)]*)\)", lines[start])
    date = m.group(1).strip() if m else ""
    body = []
    for l in lines[start + 1:]:
        if l.startswith("## "):
            break
        body.append(l)
    tagline_lines = []
    groups = []
    for l in body:
        if l.startswith("### "):
            groups.append((l[4:].strip(), []))
        elif l.startswith("- "):
            m = re.match(r"^- \*\*(.+?)\*\*:\s*(.*)$", l)
            title, text = (m.group(1), m.group(2)) if m else ("", l[2:])
            if not groups:
                groups.append(("Changes", []))
            groups[-1][1].append((title, text))
        elif l.strip() and not groups:
            tagline_lines.append(l.strip())
    return date, " ".join(tagline_lines), groups


def render_changes(groups) -> str:
    out = []
    n = 0
    for name, items in groups:
        out.append(f"#### {name}\n")
        for title, text in items:
            n += 1
            out.append(f"{n}. **{title}**: {text}" if title else f"{n}. {text}")
        out.append("")
    return "\n".join(out).rstrip() + "\n"


def render_glance(groups) -> str:
    """One table row per group: its name, how many changes, and its first three titles."""
    rows = []
    for name, items in groups:
        titles = [t for t, _ in items if t][:3]
        more = len([t for t, _ in items if t]) - len(titles)
        hl = ", ".join(titles) + (f" and {more} more" if more > 0 else "")
        rows.append(f"| **{name}** | {len(items)} | {hl} |")
    return "\n".join(rows)


def build(tag: str) -> str:
    changelog = (ROOT / "CHANGELOG.md").read_text(encoding="utf-8")
    sec = section(changelog, tag)
    if sec is None:
        raise SystemExit(f"CHANGELOG.md has no section for {tag}")
    date, tagline, groups = sec
    count = sum(len(items) for _, items in groups)
    template = (ROOT / "docs" / "release-template.md").read_text(encoding="utf-8")
    template = re.sub(r"\A<!--.*?-->\s*", "", template, flags=re.S)  # the note for editors
    values = {
        "{{TAG}}": tag,
        "{{V}}": tag.lstrip("v"),
        "{{DATE}}": date,
        "{{DATE_BADGE}}": date.replace("-", "--"),
        "{{TAGLINE}}": tagline or f"AimJuster {tag}",
        "{{COUNT}}": str(count),
        "{{GLANCE}}": render_glance(groups),
        "{{CHANGES}}": render_changes(groups).rstrip(),
        "{{REPO}}": REPO,
    }
    for k, v in values.items():
        template = template.replace(k, v)
    left = re.findall(r"\{\{[A-Z_]+\}\}", template)
    if left:
        raise SystemExit(f"unfilled placeholders: {left}")
    return template


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    if len(args) != 1 or not re.match(r"^v\d+\.\d+\.\d+$", args[0]):
        raise SystemExit("usage: python scripts/release_notes.py vX.Y.Z [--stdout]")
    text = build(args[0])
    if "--stdout" in sys.argv:
        sys.stdout.write(text)
    else:
        out = ROOT / "docs" / f"RELEASE_NOTES_{args[0]}.md"
        out.write_text(text, encoding="utf-8", newline="\n")
        print(f"wrote {out.relative_to(ROOT)}")


if __name__ == "__main__":
    main()

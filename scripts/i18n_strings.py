"""Collect the app's translatable English texts into assets/i18n/strings.json.

The app translates the texts passed to its shared building blocks (page titles and descriptions,
card titles, buttons, stat captions, pills), the sidebar's page and group names, and any text
wrapped in i18n::t("..."). Run after adding screens:  python scripts/i18n_strings.py
"""
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LIT = r'"((?:[^"\\]|\\.)*)"'
PATTERNS = [
    rf"\bheading\(\s*ui\s*,\s*{LIT}\s*,\s*{LIT}",
    rf"\bcard\(\s*(?:ui|&mut cols\[\d\]|ui\b[^,]*)\s*,\s*{LIT}",
    rf"\bprimary\(\s*ui\s*,\s*{LIT}",
    rf"\bsecondary\(\s*ui\s*,\s*{LIT}",
    rf"\bpill\(\s*ui\s*,\s*{LIT}",
    rf"\bstat\(\s*ui\s*,\s*{LIT}\s*,[^,]+,\s*{LIT}",
    rf"\bi18n::t\(\s*{LIT}",
    rf"\bi18n::s\(\s*{LIT}",
    rf"\(Page::\w+,\s*{LIT}\)",
    rf'\(\s*{LIT}\s*,\s*&\[Page::',
    rf"Step \{{ title: {LIT}, body: {LIT}",
]


def unescape(s: str) -> str:
    """A Rust string literal's text as the app sees it (\\u{..}, \\", \\\\, \\n, \\t)."""
    if "\\" not in s:
        return s
    out, i = [], 0
    while i < len(s):
        c = s[i]
        if c == "\\" and i + 1 < len(s):
            n = s[i + 1]
            if n == "u" and s[i + 2:i + 3] == "{":
                j = s.index("}", i)
                out.append(chr(int(s[i + 3:j], 16)))
                i = j + 1
                continue
            out.append({"n": "\n", "t": "\t", "r": "\r", "0": "\0"}.get(n, n))
            i += 2
            continue
        out.append(c)
        i += 1
    return "".join(out)


def main() -> None:
    found: set[str] = set()
    for f in sorted((ROOT / "src" / "app").glob("*.rs")):
        text = f.read_text(encoding="utf-8")
        for pat in PATTERNS:
            for m in re.finditer(pat, text):
                for g in m.groups():
                    if g and "{" not in g and not g.startswith("~/"):
                        found.add(unescape(g))
    # Skill and chapter texts live in the core (shown through i18n::t on the Training pages).
    core = (ROOT / "src" / "core" / "training.rs").read_text(encoding="utf-8")
    for m in re.finditer(rf"\b(?:name|about|do_this|avoid): {LIT}", core):
        g = m.group(1)
        if g and "{" not in g:
            found.add(unescape(g))
    # Cards whose texts are picked at run time: every sentence-like literal in these files.
    for name in ["lowdelay.rs", "support.rs", "promo.rs", "shortcuts.rs", "profile.rs", "account_page.rs", "quicksetup.rs", "results.rs", "audio_page.rs"]:
        text = (ROOT / "src" / "app" / name).read_text(encoding="utf-8")
        body = text.split("#[cfg(test)]")[0]
        for m in re.finditer(LIT, body):
            g = m.group(1)
            if " " in g and len(g) > 12 and "{" not in g and not g.startswith(("ms-settings", "SYSTEM", "Software")):
                found.add(unescape(g))
    # Option lists shown through i18n::s(name): the texts in `for (...) in [(..., "Text"), ...]` lines.
    # (for-loop lists)
    for f in sorted((ROOT / "src" / "app").glob("*.rs")):
        if f.name in ("tour.rs", "i18n.rs"):
            continue
        for line in f.read_text(encoding="utf-8").split("#[cfg(test)]")[0].split("\n"):
            s = line.strip()
            if s.startswith("for ") and " in [" in s:
                for m in re.finditer(LIT, s):
                    g = m.group(1)
                    if re.search(r"[A-Z][a-z]", g) and "{" not in g and not re.search(r"[./\\:_]", g.replace(" ", "")) :
                        found.add(unescape(g))
    # Texts picked at run time elsewhere (the movement speed meter).
    found.update(["Standing", "Strafing", "Still: shoot", "Moving: stop to shoot", "Hit", "Miss", "Round done", "Stars", "New best", "Menu tick", "Arcade", "Soft", "Focus (no misses)", "Silent", "Tick", "Thud", "Ding", "Laser", "BOTH MOVING"])
    # The year cards, the time of day and the colour-blind targets.
    found.update(["day", "days", "rounds played", "day in a row", "days in a row", "Your longest streak", "biggest improvement", "best score", "most played", "Red weakness", "Green weakness", "Blue weakness", "Morning", "Afternoon", "Evening", "Night"])
    out = sorted(found, key=str.lower)
    (ROOT / "assets" / "i18n" / "strings.json").write_text(json.dumps(out, ensure_ascii=False, indent=1), encoding="utf-8")
    print(f"{len(out)} texts")


if __name__ == "__main__":
    main()

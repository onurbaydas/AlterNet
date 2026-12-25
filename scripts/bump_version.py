#!/usr/bin/env python3
"""Set or check the version of AlterNet in every file that contains it.

Usage:
  python3 scripts/bump_version.py 0.2.1          set the version
  python3 scripts/bump_version.py --check 0.2.1  fail unless it is 0.2.1 everywhere

Files: Cargo.toml (workspace), Cargo.lock, alternet-browser/package.json,
package-lock.json and src-tauri/tauri.conf.json. Setting a version also moves
the [Unreleased] notes of CHANGELOG.md into a section for it.
"""
import datetime
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
BROWSER = ROOT / "alternet-browser"
CRATES = ("alternet-browser", "alternet-cli", "alternet-core", "alternet-node")

WORKSPACE = r'(\[workspace\.package\]\n(?:[^\[\n][^\n]*\n)*?version = ")([^"]+)'
LOCKED = r'(\[\[package\]\]\nname = "{}"\nversion = ")([^"]+)'
JSON_TOP = r'(\A\{\n(?:  "(?!version")[^\n]*\n)*  "version": ")([^"]+)'
JSON_LOCK_ROOT = r'("packages": \{\n    "": \{\n(?:      "(?!version")[^\n]*\n)*      "version": ")([^"]+)'

# File, pattern whose second group is the version.
PLACES = [
    (ROOT / "Cargo.toml", WORKSPACE),
    *((ROOT / "Cargo.lock", LOCKED.format(crate)) for crate in CRATES),
    (BROWSER / "package.json", JSON_TOP),
    (BROWSER / "package-lock.json", JSON_TOP),
    (BROWSER / "package-lock.json", JSON_LOCK_ROOT),
    (BROWSER / "src-tauri" / "tauri.conf.json", JSON_TOP),
]


def read(path: pathlib.Path) -> str:
    return path.read_text(encoding="utf-8")


def write(path: pathlib.Path, text: str) -> None:
    path.write_text(text, encoding="utf-8", newline="\n")


def find(path: pathlib.Path, pattern: str) -> re.Match:
    match = re.search(pattern, read(path))
    if not match:
        sys.exit(f"{path.relative_to(ROOT)}: version not found")
    return match


def check(version: str) -> int:
    wrong = 0
    for path, pattern in PLACES:
        found = find(path, pattern).group(2)
        if found != version:
            print(f"{path.relative_to(ROOT)}: {found}, expected {version}")
            wrong += 1
    # A crate with a version of its own would escape the workspace version.
    for manifest in [*ROOT.glob("alternet-*/Cargo.toml"), BROWSER / "src-tauri" / "Cargo.toml"]:
        if not re.search(r"(?m)^version\.workspace = true$", read(manifest)):
            print(f"{manifest.relative_to(ROOT)}: does not use version.workspace = true")
            wrong += 1
    if f"## [{version}]" not in read(ROOT / "CHANGELOG.md"):
        print(f"CHANGELOG.md: no section for {version}")
        wrong += 1
    if wrong:
        print("Run scripts/bump_version.py first (see RELEASING.md).")
        return 1
    print(f"version {version} everywhere")
    return 0


def bump(version: str) -> int:
    for path, pattern in PLACES:
        find(path, pattern)  # Fail before anything is written.
    for path, pattern in PLACES:
        write(path, re.sub(pattern, rf"\g<1>{version}", read(path), count=1))

    changelog = ROOT / "CHANGELOG.md"
    text = read(changelog)
    if f"## [{version}]" not in text:
        if "## [Unreleased]\n" not in text:
            sys.exit("CHANGELOG.md: no [Unreleased] section")
        today = datetime.date.today().isoformat()
        heading = f"## [Unreleased]\n\n## [{version}] - {today}\n"
        write(changelog, text.replace("## [Unreleased]\n", heading, 1))
    print(f"Version set to {version}. Check `git diff`, then see RELEASING.md.")
    return 0


def main() -> int:
    args = sys.argv[1:]
    checking = args[:1] == ["--check"]
    if checking:
        args = args[1:]
    if len(args) != 1 or not re.fullmatch(r"\d+\.\d+\.\d+(-[0-9A-Za-z.]+)?", args[0]):
        print(__doc__)
        return 2
    return check(args[0]) if checking else bump(args[0])


if __name__ == "__main__":
    sys.exit(main())

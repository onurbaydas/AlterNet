#!/usr/bin/env python3
"""Compare the Tauri commands (Rust) with the invoke() calls (TypeScript).

A mismatch would only show up as an error at run time. Reported are calls of
commands that do not exist or are not registered, and missing or unexpected
arguments. Tauri expects camelCase keys for snake_case parameters.

Usage: python3 scripts/check_invokes.py [repo_root]
"""
import pathlib
import re
import sys

root = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else ".").resolve()
RUST = root / "alternet-browser" / "src-tauri" / "src"
UI = root / "alternet-browser" / "src"

# Parameters that Tauri fills in itself. `Shared` is an alias of `State`.
INJECTED = re.compile(r"\b(State|Shared|AppHandle|Window|WebviewWindow|Webview|Request|Channel)\b")
COMMAND = re.compile(
    r"#\[tauri::command(?P<options>[^\]]*)\]\s*(?:(?:#\[[^\]]*\]|//[^\n]*)\s*)*"
    r"(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?fn\s+(?P<name>\w+)\s*(?:<[^>]*>)?\s*"
    r"\((?P<params>.*?)\)\s*(?:->|\{)",
    re.S,
)
INVOKE = re.compile(r'\binvoke\s*(?:<[^(]*?>)?\(\s*["\'](?P<name>[\w:|]+)["\']\s*(?P<args>,\s*\{)?')
OPEN, CLOSE = "([{<", ")]}>"


def split_top_level(text: str) -> list[str]:
    """Splits at commas that are not inside brackets."""
    parts, depth, current = [], 0, ""
    for char in text:
        if char in OPEN:
            depth += 1
        elif char in CLOSE:
            depth -= 1
        if char == "," and depth == 0:
            parts.append(current)
            current = ""
        else:
            current += char
    return [p.strip() for p in [*parts, current] if p.strip()]


def camel(name: str) -> str:
    first, *rest = name.split("_")
    return first + "".join(part.title() for part in rest)


def rust_commands() -> tuple[dict[str, dict[str, bool]], set[str]]:
    """Maps each command to its arguments (True: optional); and registered names."""
    commands, registered = {}, set()
    for file in sorted(RUST.rglob("*.rs")):
        text = file.read_text(encoding="utf-8")
        for match in re.finditer(r"generate_handler!\s*\[(.*?)\]", text, re.S):
            registered.update(p.split("::")[-1] for p in split_top_level(match.group(1)))
        for match in COMMAND.finditer(text):
            snake = "snake_case" in match["options"]
            args = {}
            for param in split_top_level(match["params"]):
                name, _, kind = param.partition(":")
                name = name.strip().removeprefix("mut ").strip()
                if not INJECTED.search(kind):
                    args[name if snake else camel(name)] = kind.strip().startswith("Option<")
            commands[match["name"]] = args
    return commands, registered


def object_keys(text: str, start: int) -> set[str] | None:
    """Keys of the object literal after `start`; None if it contains a spread."""
    depth, end = 1, start
    while end < len(text) and depth:
        depth += {"{": 1, "}": -1}.get(text[end], 0)
        end += 1
    entries = split_top_level(text[start : end - 1].replace("=>", ""))
    if any(entry.startswith("...") for entry in entries):
        return None
    return {re.match(r"[\w$]+", entry).group() for entry in entries if re.match(r"[\w$]+", entry)}


def main() -> int:
    commands, registered = rust_commands()
    problems, calls = [], 0
    for file in sorted([*UI.rglob("*.ts"), *UI.rglob("*.tsx")]):
        text = file.read_text(encoding="utf-8")
        for match in INVOKE.finditer(text):
            name = match["name"]
            if name.startswith("plugin:"):
                continue
            calls += 1
            where = f"{file.relative_to(root)}:{text.count(chr(10), 0, match.start()) + 1}: {name}"
            if name not in commands:
                problems.append(f"{where}: no such command")
                continue
            if name not in registered:
                problems.append(f"{where}: not registered in generate_handler!")
            given = object_keys(text, match.end()) if match["args"] else set()
            if given is None:
                continue
            expected = commands[name]
            missing = sorted(k for k, optional in expected.items() if k not in given and not optional)
            unexpected = sorted(given - expected.keys())
            if missing or unexpected:
                problems.append(f"{where}: missing {missing}, unexpected {unexpected}")
    print("\n".join(problems))
    print(f"{len(commands)} commands, {calls} calls, {len(problems)} problem(s)")
    if not commands or not calls:
        print("Nothing was compared: the source layout has changed.")
        return 1
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())

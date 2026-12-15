"""Check generated context structure, without running documented commands.

Scope: root context, docs/*.md, .agents Markdown and AGENTS command bullets. Links must
resolve inside this project; skill frontmatter is a small scalar-only contract.
This is not a semantic analyzer, behavior verifier, or proof of skill use.
"""

from __future__ import annotations

import ast
import json
import re
import shlex
import sys
from pathlib import Path
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[1]
LINK = re.compile(r"!?\[[^\]]*\]\(([^\s)]+)(?:\s+\"[^\"]*\")?\)")
COMMAND = re.compile(r"^- (Setup|Run|Check|Build|Verify|Context): `([^`]+)`$", re.M)
NAME = re.compile(r"[a-z0-9]+(?:-[a-z0-9]+)*")


def inside(path: Path) -> bool:
    return path.resolve().is_relative_to(ROOT)


def check_command(command: str) -> list[str]:
    """Validate documented executable/owner structure; never invoke a shell."""
    try:
        words = shlex.split(command)
    except ValueError as error:
        return [f"invalid command quoting: {error}"]
    if not words or any(word in {"&&", "||", ";", "|", ">", "<"} for word in words):
        return ["expected one direct command, not a shell expression"]
    executable, *args = words
    if executable in {"python", "python3", "node"}:
        if not args:
            return ["interpreter command has no target"]
        if args[0] == "-m" and executable.startswith("python"):
            if len(args) < 2:
                return ["Python module target is missing"]
            module = ROOT.joinpath(*args[1].split("."))
            return (
                []
                if module.with_suffix(".py").is_file()
                or (module / "__main__.py").is_file()
                else [f"missing Python module: {args[1]}"]
            )
        target = ROOT / args[0]
        if not inside(target) or not target.is_file() or target.is_symlink():
            return [f"missing or unsafe script target: {args[0]}"]
        if executable.startswith("python"):
            try:
                ast.parse(target.read_text(encoding="utf-8"), filename=args[0])
            except (SyntaxError, UnicodeError, OSError) as error:
                return [f"invalid Python script: {error}"]
        return []
    if executable == "npm":
        try:
            manifest = json.loads((ROOT / "package.json").read_text(encoding="utf-8"))
        except (OSError, ValueError) as error:
            return [f"cannot read package.json: {error}"]
        if args and args[0] in {"ci", "install"}:
            return []
        script = (
            args[1] if len(args) > 1 and args[0] == "run" else args[0] if args else ""
        )
        value = manifest.get("scripts", {}).get(script)
        return (
            []
            if isinstance(value, str) and value.strip()
            else [f"missing npm script: {script}"]
        )
    if executable == "cargo":
        return (
            []
            if (ROOT / "Cargo.toml").is_file() and args
            else ["missing Cargo.toml or cargo subcommand"]
        )
    return [
        f"unsupported documented executable: {executable}; extend this structural checker for its actual owner"
    ]


def check() -> list[str]:
    errors: list[str] = []
    agents = ROOT / "AGENTS.md"
    skills = ROOT / ".agents" / "skills"
    if not agents.is_file():
        errors.append("missing AGENTS.md")
    if not skills.is_dir():
        errors.append("missing .agents/skills")
    documents = [
        agents,
        *(
            ROOT / name
            for name in ("README.md", "SPEC.md", "PLAN.md")
            if (ROOT / name).is_file()
        ),
        *sorted((ROOT / "docs").glob("*.md")),
        *sorted((ROOT / ".agents").rglob("*.md")),
    ]
    for path in documents:
        if not inside(path) or path.is_symlink():
            errors.append(f"unsafe context path: {path}")
            continue
        try:
            content = path.read_text(encoding="utf-8")
        except (OSError, UnicodeError) as error:
            errors.append(f"{path.relative_to(ROOT)}: {error}")
            continue
        label = path.relative_to(ROOT).as_posix()
        if "{{" in content or "{%" in content:
            errors.append(f"{label}: unresolved template expression")
        for match in LINK.finditer(content):
            link = match.group(1).strip("<>")
            parsed = urlsplit(link)
            if parsed.scheme or parsed.netloc or not parsed.path:
                continue
            target = path.parent / unquote(parsed.path)
            if not inside(target) or not target.exists():
                errors.append(f"{label}: broken or escaping link: {link}")
        if path.name == "SKILL.md":
            frontmatter = re.match(r"\A---\n(.*?)\n---(?:\n|\Z)", content, re.S)
            if not frontmatter:
                errors.append(f"{label}: missing frontmatter")
                continue
            fields = {}
            for line in frontmatter.group(1).splitlines():
                if ":" not in line:
                    errors.append(f"{label}: expected scalar metadata field")
                    continue
                key, value = line.split(":", 1)
                if key in fields:
                    errors.append(f"{label}: duplicate metadata field {key}")
                fields[key] = value.strip().strip("\"'")
            name, description = fields.get("name", ""), fields.get("description", "")
            if not NAME.fullmatch(name) or len(name) > 64 or name != path.parent.name:
                errors.append(f"{label}: invalid skill name/directory")
            if (
                not description
                or len(description) > 1024
                or any(char in description for char in "<>")
            ):
                errors.append(f"{label}: invalid skill description")
    if agents.is_file():
        commands = COMMAND.findall(agents.read_text(encoding="utf-8"))
        for expected in ("Setup", "Run", "Check", "Build", "Verify", "Context"):
            selected = [command for label, command in commands if label == expected]
            if len(selected) != 1:
                errors.append(f"AGENTS.md: expected exactly one {expected} command")
            for command in selected:
                errors.extend(
                    f"AGENTS.md {expected}: {error}" for error in check_command(command)
                )
    if not list(skills.glob("*/SKILL.md")):
        errors.append("no discoverable skills")
    return errors


if __name__ == "__main__":
    findings = check()
    for finding in findings:
        print(f"ERROR: {finding}", file=sys.stderr)
    if findings:
        raise SystemExit(1)
    print(
        "PASS: context links, skill metadata and command structure (commands not executed; no semantic or skill-use claim)"
    )

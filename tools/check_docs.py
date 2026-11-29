#!/usr/bin/env python3
"""Check the integrity of the repository documentation.

Verifies three things that reviewers should not have to check by hand:

  1. every relative link resolves, including heading anchors;
  2. every Markdown table has a consistent number of columns;
  3. every requirement identifier referenced anywhere is defined in
     docs/00-audit/requirements-and-risks.md.

Exit code 0 means clean, 1 means findings were reported.

Usage:
    python3 tools/check_docs.py [--root DIR]

Standard library only, on purpose: the check must run on a bare checkout with
no toolchain installed.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

REQUIREMENTS_DOC = Path("docs/00-audit/requirements-and-risks.md")
ID_PATTERN = re.compile(r"`([CDPAOR]-\d{2})`")
LINK_PATTERN = re.compile(r"\[[^\]]*\]\(([^)]+)\)")
HEADING_PATTERN = re.compile(r"^(#{1,6})\s+(.*)$", re.MULTILINE)
FENCE_PATTERN = re.compile(r"^```", re.MULTILINE)
SKIP_DIRS = {".git", ".openhands", "node_modules", "target"}


def anchor_of(heading: str) -> str:
    """Approximate the GitHub heading anchor for a heading line."""
    text = heading.strip().lower()
    text = re.sub(r"[^\w\s-]", "", text)
    return re.sub(r"\s+", "-", text)


def iter_docs(root: Path):
    for path in sorted(root.rglob("*.md")):
        if any(part in SKIP_DIRS for part in path.relative_to(root).parts):
            continue
        yield path


def check_links(root: Path, docs: dict[Path, str]) -> list[str]:
    anchors = {
        path: {anchor_of(m.group(2)) for m in HEADING_PATTERN.finditer(text)}
        for path, text in docs.items()
    }
    findings = []
    for path, text in docs.items():
        for match in LINK_PATTERN.finditer(text):
            target = match.group(1).strip()
            if target.startswith(("http://", "https://", "mailto:")):
                continue
            if target.startswith("#"):
                if target[1:] not in anchors[path]:
                    findings.append(f"{path}: missing anchor {target}")
                continue
            file_part, _, anchor = target.partition("#")
            destination = (path.parent / file_part).resolve()
            if not destination.exists():
                findings.append(f"{path}: missing file {target}")
            elif anchor and destination.suffix == ".md":
                if anchor not in anchors.get(destination, set()):
                    findings.append(f"{path}: missing anchor {target}")
    return findings


def check_tables(docs: dict[Path, str]) -> list[str]:
    findings = []
    for path, text in docs.items():
        block: list[str] = []

        def flush() -> None:
            if len(block) < 2:
                return
            widths = {row.replace("\\|", "").count("|") for row in block}
            if len(widths) > 1:
                findings.append(
                    f"{path}: table starting {block[0].strip()[:60]!r} "
                    f"has {sorted(widths)} columns"
                )

        for line in text.splitlines():
            if line.strip().startswith("|"):
                block.append(line)
            else:
                flush()
                block = []
        flush()
    return findings


def check_ids(root: Path, docs: dict[Path, str]) -> list[str]:
    source = root / REQUIREMENTS_DOC
    if not source.exists():
        return [f"{REQUIREMENTS_DOC}: not found, cannot verify requirement ids"]
    defined = set(re.findall(r"([CDPAOR]-\d{2})", source.read_text(encoding="utf-8")))
    findings = []
    for path, text in docs.items():
        for identifier in sorted(set(ID_PATTERN.findall(text))):
            if identifier not in defined:
                findings.append(f"{path}: undefined requirement id {identifier}")
    return findings


def check_fences(docs: dict[Path, str]) -> list[str]:
    findings = []
    for path, text in docs.items():
        if len(FENCE_PATTERN.findall(text)) % 2:
            findings.append(f"{path}: unbalanced code fences")
    return findings


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", default=".", help="repository root (default: .)")
    args = parser.parse_args()

    root = Path(args.root).resolve()
    docs = {path: path.read_text(encoding="utf-8") for path in iter_docs(root)}

    findings = [
        *check_links(root, docs),
        *check_tables(docs),
        *check_fences(docs),
        *check_ids(root, docs),
    ]

    for finding in findings:
        print(f"error: {finding}", file=sys.stderr)
    print(f"checked {len(docs)} documents, {len(findings)} problem(s)")
    return 1 if findings else 0


if __name__ == "__main__":
    raise SystemExit(main())

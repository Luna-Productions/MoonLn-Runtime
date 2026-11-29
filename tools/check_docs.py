#!/usr/bin/env python3
"""Check the integrity of the repository documentation.

Verifies the properties a reviewer should not have to check by hand:

  1. every relative link resolves, including heading anchors;
  2. every Markdown table has a consistent number of columns;
  3. every code fence is closed;
  4. every requirement identifier referenced anywhere is defined in
     docs/00-audit/requirements-and-risks.md;
  5. every document under docs/ is reachable from docs/README.md;
  6. every ADR file is listed in docs/03-decisions/ADR-index.md.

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
INDEX_DOC = Path("docs/README.md")
ADR_DIR = Path("docs/03-decisions")
ADR_INDEX = ADR_DIR / "ADR-index.md"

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


def link_targets(path: Path, text: str):
    """Yield (raw target, resolved path, anchor) for every local link."""
    for match in LINK_PATTERN.finditer(text):
        target = match.group(1).strip()
        if target.startswith(("http://", "https://", "mailto:")):
            continue
        if target.startswith("#"):
            yield target, path, target[1:]
            continue
        file_part, _, anchor = target.partition("#")
        yield target, (path.parent / file_part).resolve(), anchor


def check_links(docs: dict[Path, str]) -> list[str]:
    anchors = {
        path: {anchor_of(m.group(2)) for m in HEADING_PATTERN.finditer(text)}
        for path, text in docs.items()
    }
    findings = []
    for path, text in docs.items():
        for raw, destination, anchor in link_targets(path, text):
            if not destination.exists():
                findings.append(f"{path}: missing file {raw}")
            elif anchor and destination.suffix == ".md":
                if anchor not in anchors.get(destination, set()):
                    findings.append(f"{path}: missing anchor {raw}")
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


def check_fences(docs: dict[Path, str]) -> list[str]:
    return [
        f"{path}: unbalanced code fences"
        for path, text in docs.items()
        if len(FENCE_PATTERN.findall(text)) % 2
    ]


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


def reachable_from_index(root: Path, docs: dict[Path, str]) -> set[Path]:
    start = (root / INDEX_DOC).resolve()
    seen = {start}
    queue = [start]
    while queue:
        current = queue.pop()
        text = docs.get(current)
        if text is None:
            continue
        for _, destination, _ in link_targets(current, text):
            if destination.suffix != ".md":
                continue
            if destination in docs and destination not in seen:
                seen.add(destination)
                queue.append(destination)
    return seen


def check_reachability(root: Path, docs: dict[Path, str]) -> list[str]:
    """Every document under docs/ must be linked, directly or transitively."""
    seen = reachable_from_index(root, docs)
    docs_root = (root / "docs").resolve()
    return [
        f"{path.relative_to(root)}: not reachable from {INDEX_DOC}"
        for path in docs
        if docs_root in path.parents and path not in seen
    ]


def check_adr_index(root: Path, docs: dict[Path, str]) -> list[str]:
    """Every ADR file must appear in the ADR index."""
    adr_dir = (root / ADR_DIR).resolve()
    index = (root / ADR_INDEX).resolve()
    if index not in docs:
        return [f"{ADR_INDEX}: not found"]
    listed = {
        destination
        for _, destination, _ in link_targets(index, docs[index])
        if destination.suffix == ".md"
    }
    return [
        f"{path.relative_to(root)}: ADR is not listed in {ADR_INDEX}"
        for path in docs
        if path.parent == adr_dir
        and path != index
        and path.name.startswith("ADR-")
        and path not in listed
    ]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", default=".", help="repository root (default: .)")
    args = parser.parse_args()

    root = Path(args.root).resolve()
    docs = {path: path.read_text(encoding="utf-8") for path in iter_docs(root)}

    findings = [
        *check_links(docs),
        *check_tables(docs),
        *check_fences(docs),
        *check_ids(root, docs),
        *check_reachability(root, docs),
        *check_adr_index(root, docs),
    ]

    for finding in findings:
        print(f"error: {finding}", file=sys.stderr)
    print(f"checked {len(docs)} documents, {len(findings)} problem(s)")
    return 1 if findings else 0


if __name__ == "__main__":
    raise SystemExit(main())

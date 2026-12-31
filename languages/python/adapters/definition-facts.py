from __future__ import annotations

import ast
import importlib
import json
import sys
import tokenize
from pathlib import Path

sys.dont_write_bytecode = True
ADAPTERS = Path(__file__).resolve().parent
sys.path[:0] = [
    str(ADAPTERS / "facts"),
    str(ADAPTERS / "facts" / "trees"),
    str(ADAPTERS.parent / "rules"),
]
UNREADABLE = (SyntaxError, ValueError, RecursionError, OSError, tokenize.TokenError)


def facts_in(root: Path, relative: str, imports: object) -> object:
    facts = importlib.import_module("python_facts")
    try:
        path = (root / relative).resolve()
        if not path.is_relative_to(root.resolve()):
            return ValueError("outside the project")
        source = path.read_bytes()
        tree = ast.parse(source, relative)
        return facts.facts_of(relative, tree, facts.decoded(source), imports)
    except UNREADABLE as error:
        return error


def scan(root: str, entries: list[list[object]]) -> tuple[dict[str, object], list[str]]:
    kept = importlib.import_module("walking.kept")
    parsed = {str(relative): imports for relative, imports in entries}
    scanned: dict[str, object] = {}
    unread: list[str] = []
    for relative in kept.each_file(list(parsed)):
        found = facts_in(Path(root), relative, parsed[relative])
        if isinstance(found, Exception):
            unread.append(f"{relative}: {found}")
        else:
            scanned[relative] = found
    return scanned, unread


def main(request_file: str) -> None:
    with Path(request_file).open(encoding="utf-8") as handle:
        request, *entries = (json.loads(line) for line in handle)
    scanned, unread = scan(request["root"], entries)
    sys.stderr.writelines(f"{line}\n" for line in unread)
    json.dump(scanned, sys.stdout)


if __name__ == "__main__":
    main(sys.argv[1])

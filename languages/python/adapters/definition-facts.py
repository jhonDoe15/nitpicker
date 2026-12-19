import ast
import json
import os
import sys
import tokenize

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [
    os.path.join(HERE, "facts"),
    os.path.join(HERE, "facts", "trees"),
    os.path.join(os.path.dirname(HERE), "rules"),
]

from python_facts import decoded, facts_of


def scan(request):
    scanned = {}
    for relative in request["files"]:
        if "imports" in request and relative not in request["imports"]:
            continue
        try:
            with open(os.path.join(request["root"], relative), "rb") as handle:
                source = handle.read()
            tree = ast.parse(source, relative)
            imports = request.get("imports", {}).get(relative, [])
            canonical = request.get("canonical", {}).get(relative, {})
            scanned[relative] = facts_of(relative, tree, decoded(source), imports, canonical)
        except (SyntaxError, ValueError, RecursionError, OSError, tokenize.TokenError):
            continue
    return scanned


if __name__ == "__main__":
    with open(sys.argv[1], encoding="utf-8") as handle:
        json.dump(scan(json.load(handle)), sys.stdout)

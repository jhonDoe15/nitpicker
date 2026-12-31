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


def scan(root, entries):
    from walking.kept import each_file

    parsed = dict(entries)
    scanned = {}
    for relative in each_file(list(parsed)):
        try:
            with open(os.path.join(root, relative), "rb") as handle:
                source = handle.read()
            tree = ast.parse(source, relative)
            text = decoded(source)
            scanned[relative] = facts_of(relative, tree, text, parsed[relative])
        except (SyntaxError, ValueError, RecursionError, OSError, tokenize.TokenError):
            continue
    return scanned


if __name__ == "__main__":
    with open(sys.argv[1], encoding="utf-8") as handle:
        request, *entries = (json.loads(line) for line in handle)
    json.dump(scan(request["root"], entries), sys.stdout)

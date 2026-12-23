"""Compares the listed Rust writes with the field assignments and struct literals of the compiler's MIR.

usage: rust-writes.py <engine> <project> <source folder> <mir file>, the MIR built with
RUSTC_BOOTSTRAP=1 RUSTFLAGS="--emit=mir -Zmir-include-spans=yes" cargo build
"""

import json
import pathlib
import re
import subprocess
import sys
import tempfile

engine, project, sources, mir = sys.argv[1], pathlib.Path(sys.argv[2]), sys.argv[3], pathlib.Path(sys.argv[4])
names = sorted(str(path.relative_to(project)) for path in (project / sources).rglob("*.rs"))
with tempfile.TemporaryDirectory() as work:
    listed, out = pathlib.Path(work, "files.txt"), pathlib.Path(work, "state.json")
    listed.write_text("\n".join(names))
    flags = ["--language", "rust", "--project", project, "--files", listed, "--out", out]
    subprocess.run([engine, "state", *flags], check=True)
    state = json.loads(out.read_text())

files = {file["file"]: {owner["name"]: owner for owner in file["owners"]} for file in state["files"]}
lines = {name: (project / name).read_text().splitlines() for name in files}
everywhere = {}
for owners in files.values():
    for name, owner in owners.items():
        everywhere.setdefault(name, []).append(owner)


def simple(kind):
    plain = re.sub(r"<.*", "", kind.removeprefix("&").removeprefix("mut ").strip())
    return plain.rsplit("::", 1)[-1]


SPAN = r"// scope \d+ at (\S+?):(\d+):\d+: (\d+):\d+"
expected = set()
types = {}
for text in mir.read_text().splitlines():
    if text.startswith("fn ") or text.startswith("const ") or text.startswith("static "):
        types = {}
    for local, kind in re.findall(r"(_\d+): (&?(?:mut )?[\w:]+)", text):
        types.setdefault(local, kind)
    span = re.search(SPAN, text)
    if not span or span.group(1) not in files:
        continue
    file, first, last = span.group(1), int(span.group(2)), int(span.group(3))
    owners = files[file]
    assigned = re.match(r"\s*\((?:\(\*(_\d+)\)|(_\d+))\.(\d+): .*?\) = ", text)
    built = re.match(r"\s*\S+ = ([\w:]+?)(?:::<.*>)? \{ (\w+: .*) \};", text)
    if assigned and "PhantomData" not in text:
        name = simple(types.get(assigned.group(1) or assigned.group(2), ""))
        fields = [
            field for field in (owners[name]["fields"] if name in owners else [])
            if not re.search(r"cfg\((not\(unix\)|windows)", lines[file][field["line"] - 2])
        ]
        index = int(assigned.group(3))
        if index < len(fields):
            expected.add((file, name, fields[index]["name"], first, last))
    elif built and simple(built.group(1)) in owners:
        name = simple(built.group(1))
        known = {field["name"] for field in owners[name]["fields"]}
        for field in re.findall(r"(?:^|, )(\w+): ", built.group(2)):
            if field in known:
                expected.add((file, name, field, first, last))

counted = {"listed": 0, "open": 0, "derived": 0, "missed": 0}
for file, name, field, first, last in sorted(expected):
    owner = files[file][name]
    opened = next(known["open"] for known in owner["fields"] if known["name"] == field)
    source = lines[file][first - 1]
    if opened not in (None, "never-written"):
        counted["open"] += 1
    elif any(write["field"] == field and first <= write["line"] <= last for write in owner["writes"]):
        counted["listed"] += 1
    elif source.strip().startswith("#[derive"):
        counted["derived"] += 1
    else:
        counted["missed"] += 1
        print("MISSED", file, f"{first}-{last}", f"{name}.{field}", source.strip(), file=sys.stderr)

reasons = {}
for owners in files.values():
    for owner in owners.values():
        for field in owner["fields"]:
            reasons[field["open"] or "closed"] = reasons.get(field["open"] or "closed", 0) + 1
print(json.dumps({"files": len(names), "writes": counted, "fields": reasons}, sort_keys=True))
unread = state.get("handBacks", [])
if unread or not counted["listed"]:
    print("nothing was proved: unread files or no write compared", unread[:3], file=sys.stderr)
sys.exit(1 if counted["missed"] or unread or not counted["listed"] else 0)

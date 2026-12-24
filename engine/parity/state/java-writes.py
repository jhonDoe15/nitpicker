"""Compares the listed Java writes with the putfield instructions of the compiled classes.

usage: java-writes.py <engine> <project> <source folder> <classes folder>   (compile the project first)

Set JAVA_HOME to the JDK that compiled the classes. CLASSPATH_JARS, a path list, names the libraries.
"""

import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile

engine, project, sources, classes = sys.argv[1], pathlib.Path(sys.argv[2]), sys.argv[3], pathlib.Path(sys.argv[4])
names = sorted(str(path.relative_to(project)) for path in (project / sources).rglob("*.java"))
with tempfile.TemporaryDirectory() as work:
    listed, out = pathlib.Path(work, "files.txt"), pathlib.Path(work, "state.json")
    listed.write_text("\n".join(names))
    flags = ["--language", "java", "--whole-project", "--project", project, "--files", listed, "--out", out]
    if os.environ.get("CLASSPATH_JARS"):
        flags += ["--classpath", os.environ["CLASSPATH_JARS"]]
    if os.environ.get("JAVA_HOME"):
        flags += ["--jdk", os.environ["JAVA_HOME"]]
    subprocess.run([engine, "state", *flags], check=True)
    state = json.loads(out.read_text())

owners = {}
for file in state["files"]:
    for owner in file["owners"]:
        owners.setdefault((str(pathlib.Path(file["file"]).relative_to(sources)), owner["name"]), []).append(owner)

declared_in = {}
parents = {}
puts = []
for compiled in sorted(classes.rglob("*.class")):
    text = subprocess.run(["javap", "-c", "-l", "-p", compiled], capture_output=True, text=True, check=True).stdout
    source = re.search(r'^Compiled from "(.+)"', text, re.M)
    if not source:
        continue
    name = re.sub(r"^META-INF/versions/\d+/", "", compiled.relative_to(classes).with_suffix("").as_posix())
    file = (pathlib.PurePosixPath(name).parent / source.group(1)).as_posix()
    header = re.search(r"^[^\n{]*?\b(?:class|interface) [^\n{]*?\bextends ([\w.$]+)", text, re.M)
    if header:
        parents[name] = header.group(1).replace(".", "/")
    for field in re.finditer(r"^  (?![^\n]*\()[^\n=]*?([\w$]+);$", text, re.M):
        declared_in[(name, field.group(1))] = file
    for method in re.split(r"\n\n", text):
        lines = [(int(offset), int(line)) for line, offset in re.findall(r"line (\d+): (\d+)", method)]
        header = method.strip().splitlines()[0] if method.strip() else ""
        for offset, target in re.findall(r"^\s*(\d+): put(?:field|static)\s+#\d+\s+// Field ([^:]+):", method, re.M):
            owner, _, field = target.rpartition(".")
            before = [line for at, line in sorted(lines) if at <= int(offset)]
            owner = owner.strip('"') or name
            puts.append((owner, field.strip('"'), before[-1] if before else None, header, file))


def declaring(owner, field):
    while owner and (owner, field) not in declared_in:
        owner = parents.get(owner)
    return owner


counted = {"listed": 0, "open": 0, "no-owner": 0, "constant": 0, "missed": 0, "from-other-files": 0}
taken = {}


def where(owner, write, file):
    other = owner["methods"][write["method"]].get("file")
    return str(pathlib.Path(other).relative_to(sources)) if other else file
for static_type, field, line, header, written_in in sorted(puts, key=lambda put: (put[0], put[1], put[2] or 0, put[3])):
    owner = declaring(static_type, field)
    if owner is None or "$" in field:
        continue
    file = declared_in[(owner, field)]
    simple = re.split(r"[/$]", owner)[-1]
    found = owners.get((file, simple), [])
    fields = [known for one in found for known in one["fields"] if known["name"] == field]
    if not fields:
        counted["no-owner" if not found else "constant"] += 1
        print("unmatched", owner, field, line, file=sys.stderr)
    elif all(known["open"] not in (None, "never-written") for known in fields):
        counted["open"] += 1
    else:
        used = taken.setdefault((file, simple, field), {})
        accessor = "access$" in header
        near = [
            (where(one, write, file), write["line"])
            for one in found
            for write in one["writes"]
            if write["field"] == field
            and line is not None
            and (
                accessor
                and "." in one["methods"][write["method"]]["name"]
                or where(one, write, file) == written_in
                and (abs(write["line"] - line) <= 6 or one["methods"][write["method"]]["name"] == "<fields>")
            )
        ]
        free = sorted((at for at in near if used.get(at, line) == line), key=lambda at: abs(at[1] - (line or 0)))
        if free:
            if not accessor:
                used[free[0]] = line
            counted["listed"] += 1
            counted["from-other-files"] += written_in != file
        else:
            counted["missed"] += 1
            print("MISSED", owner, field, written_in, line, header, file=sys.stderr)

declared = [field for file in state["files"] for owner in file["owners"] for field in owner["fields"]]
reasons = {}
for field in declared:
    reasons[field["open"] or "closed"] = reasons.get(field["open"] or "closed", 0) + 1
print(json.dumps({"files": len(names), "putfields": counted, "fields": reasons}, sort_keys=True))
unread = state.get("handBacks", [])
if unread or not counted["listed"]:
    print("nothing was proved: unread files or no write compared", unread[:3], file=sys.stderr)
sys.exit(1 if counted["missed"] or unread or not counted["listed"] else 0)

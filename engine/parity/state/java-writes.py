import json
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
    flags = ["--language", "java", "--project", project, "--files", listed, "--out", out]
    subprocess.run([engine, "state", *flags], check=True)
    state = json.loads(out.read_text())

owners = {}
for file in state["files"]:
    for owner in file["owners"]:
        owners.setdefault((str(pathlib.Path(file["file"]).relative_to(sources)), owner["name"]), []).append(owner)

private = {}
puts = []
for compiled in sorted(classes.rglob("*.class")):
    text = subprocess.run(["javap", "-c", "-l", "-p", compiled], capture_output=True, text=True, check=True).stdout
    source = re.search(r'^Compiled from "(.+)"', text, re.M)
    if not source:
        continue
    name = re.sub(r"^META-INF/versions/\d+/", "", compiled.relative_to(classes).with_suffix("").as_posix())
    file = (pathlib.PurePosixPath(name).parent / source.group(1)).as_posix()
    for field in re.finditer(r"^  private [^\n(]*?([\w$]+);$", text, re.M):
        private[(name, field.group(1))] = file
    for method in re.split(r"\n\n", text):
        lines = [(int(offset), int(line)) for line, offset in re.findall(r"line (\d+): (\d+)", method)]
        header = method.strip().splitlines()[0] if method.strip() else ""
        for offset, target in re.findall(r"^\s*(\d+): put(?:field|static)\s+#\d+\s+// Field ([^:]+):", method, re.M):
            owner, _, field = target.rpartition(".")
            before = [line for at, line in sorted(lines) if at <= int(offset)]
            puts.append((owner.strip('"') or name, field.strip('"'), before[-1] if before else None, header))

counted = {"listed": 0, "open": 0, "no-owner": 0, "constant": 0, "missed": 0}
for owner, field, line, header in puts:
    file = private.get((owner, field))
    if file is None or "$" in field:
        continue
    simple = re.split(r"[/$]", owner)[-1]
    found = owners.get((file, simple), [])
    fields = [known for one in found for known in one["fields"] if known["name"] == field]
    if not fields:
        counted["no-owner" if not found else "constant"] += 1
        print("unmatched", owner, field, line, file=sys.stderr)
    elif all(known["open"] for known in fields):
        counted["open"] += 1
    elif any(write["field"] == field and (header.startswith("static ") and "access$" in header
             and "." in one["methods"][write["method"]]["name"] or abs(write["line"] - line) <= 6)
             for one in found for write in one["writes"]):
        counted["listed"] += 1
    else:
        counted["missed"] += 1
        print("MISSED", owner, field, line, header, file=sys.stderr)

declared = [field for file in state["files"] for owner in file["owners"] for field in owner["fields"]]
reasons = {}
for field in declared:
    reasons[field["open"] or "closed"] = reasons.get(field["open"] or "closed", 0) + 1
print(json.dumps({"files": len(names), "putfields": counted, "fields": reasons}, sort_keys=True))
sys.exit(1 if counted["missed"] else 0)

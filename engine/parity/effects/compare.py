#!/usr/bin/env python3
"""Compares the engine's effects analysis with the Java pass on the same module inputs.

    compare.py --asm <folder with asm, asm-tree and asm-analysis jars> --engine <nitpicker-engine binary>
               [--full] [--work <folder>] <input.txt>...

Each input is a file the Java pass takes: lines `main <class folder>`, `classpath <entry>`, `dependency <entry>`,
`resources <folder>`, `option <key>=<value>`. For each one the script runs both sides and compares the parsed
reports (notes, then `covered` and `violations` as multisets and in order) and the debug dumps of the flow facts
(loops, function objects, summaries, operand producers). Parsed JSON, not bytes: the Java side prints two notes in
no fixed member order.

The Java side is `Subset.java`: the pass with only the rules the engine has. With `--full` it is the whole pass
(`nitpicker.effects.Effects`); its rows of other rules are left out and no dumps are compared.
Exit status 1 when anything differs.
"""
import argparse
import collections
import json
import pathlib
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
PASS = HERE.parents[2] / "languages" / "java" / "gradle" / "effects"
ENGINE_RULES = {
    "IoCallInLoop", "AccumulatorCopyInLoop", "CheckThenWriteWithoutLock", "RemoteCallInTransaction",
    "RemoteCallUnderLock", "RetryWithoutIdempotency", "DualWriteWithoutOutbox", "RetryWithStaleObject",
    "AsyncMethodDoesBlockingWork", "WaitOnAsyncTwin", "JobLoopWithoutItemIsolation", "LazyRelationInLoop",
    "GraphqlFieldPerParent", "ReactiveLookupPerElement", "RowsChangedInMemory", "EntityLoadedForOneColumn",
    "EntityLoadedForExistence", "SoftDeleteFilterMissing", "DeletedItemInMemory", "HandlerWithoutAuth",
}


def run(command, **options):
    done = subprocess.run(command, capture_output=True, text=True, **options)
    if done.returncode != 0:
        sys.exit(f"{' '.join(map(str, command))}\n{done.stdout}{done.stderr}")
    return done


def compiled(asm, work):
    classes = work / "pass"
    if not classes.exists():
        sources = [str(file) for file in PASS.rglob("*.java")] + [str(HERE / "Subset.java")]
        run(["javac", "-nowarn", "-proc:none", "--release", "17", "-cp", asm, "-d", str(classes), *sources])
    return classes


def key(row):
    return json.dumps(row, sort_keys=True)


def rows_differ(name, java, engine):
    wanted = [row for row in java if row.get("rule") in ENGINE_RULES]
    if wanted == engine:
        return []
    left, right = collections.Counter(map(key, wanted)), collections.Counter(map(key, engine))
    if left == right:
        return [f"{name}: same rows in another order"]
    notes = [f"{name}: only java: {row}" for row in (left - right)]
    return notes + [f"{name}: only engine: {row}" for row in (right - left)]


def first_difference(java, engine):
    with open(java) as left, open(engine) as right:
        for number, (mine, theirs) in enumerate(zip(left, right), 1):
            if mine != theirs:
                return f"dump line {number}:\n  java:   {mine.rstrip()}\n  engine: {theirs.rstrip()}"
        if left.readline() or right.readline():
            return "dumps differ in length"
    return None


def compare(input_file, arguments, classes, work):
    out = work / pathlib.Path(input_file).resolve().parent.name
    out.mkdir(parents=True, exist_ok=True)
    java_report, engine_report = out / "java.json", out / "engine.json"
    java_dump, engine_dump = out / "java.dump", out / "engine.dump"
    main = "nitpicker.effects.Effects" if arguments.full else "nitpicker.effects.Subset"
    dumps = [] if arguments.full else [str(java_dump)]
    run(["java", "-cp", f"{classes}:{arguments.asm_path}", main, str(java_report), input_file, *dumps])
    engine = [arguments.engine, "effects", "--input", input_file, "--output", str(engine_report)]
    run(engine + ([] if arguments.full else ["--dump", str(engine_dump)]))
    java, engine = json.loads(java_report.read_text()), json.loads(engine_report.read_text())
    notes = ["classes", "skipped", "unreadableLibraries", "unresolved"] + ([] if arguments.full else ["degraded"])
    found = [f"{note}: java {java.get(note)} engine {engine.get(note)}" for note in notes if java.get(note) != engine.get(note)]
    for name in ("covered", "violations"):
        found += rows_differ(name, java[name], engine[name])
    if not arguments.full:
        different = first_difference(java_dump, engine_dump)
        found += [different] if different else []
    count = f"{len(engine['violations'])} violations, {len(engine['covered'])} covered"
    print(f"{'DIFFERENT' if found else 'same'}  {input_file}  ({count})")
    for line in found[:40]:
        print(f"  {line}")
    return not found


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--asm", required=True)
    parser.add_argument("--engine", required=True)
    parser.add_argument("--full", action="store_true")
    parser.add_argument("--work")
    parser.add_argument("inputs", nargs="+")
    arguments = parser.parse_args()
    arguments.asm_path = ":".join(str(jar) for jar in sorted(pathlib.Path(arguments.asm).glob("*.jar")))
    work = pathlib.Path(arguments.work or tempfile.mkdtemp(prefix="effects-compare-"))
    classes = compiled(arguments.asm_path, work)
    same = [compare(input_file, arguments, classes, work) for input_file in arguments.inputs]
    sys.exit(0 if all(same) else 1)


if __name__ == "__main__":
    main()

#!/bin/sh
# Writes tests/expected/java-structure.json and java-structure-classes.json: what the JVM program
# languages/java/gradle/StructureMetrics.java prints for tests/fixtures/java-structure. Needs a JDK (21) on PATH.
# Run from anywhere: sh engine/parity/java-structure/expected.sh
set -eu
here=$(cd "$(dirname "$0")" && pwd)
engine=$(cd "$here/../.." && pwd)
programs=$(cd "$engine/.." && pwd)/languages/java/gradle
fixture=$engine/tests/fixtures/java-structure
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac -d "$work/classes" "$programs/StructureMetrics.java" "$programs"/structure/*.java "$programs"/structure/measure/*.java
java -cp "$work/classes" StructureMetrics "$work/structure.json" "$work/classes.json" "$fixture" src/main/java
python3 -m json.tool --indent 1 "$work/structure.json" > "$engine/tests/expected/java-structure.json"
python3 -m json.tool --indent 1 "$work/classes.json" > "$engine/tests/expected/java-structure-classes.json"

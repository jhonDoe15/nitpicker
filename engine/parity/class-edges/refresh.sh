#!/bin/bash
# refresh.sh : compiles the fixtures of tests/fixtures/class-edges with the javac of JAVA_HOME (JDK 21) and writes what
# the jdeps of the same JDK prints for them (`-verbose:class -filter:none`) to tests/expected/class-edges.txt, as
# sorted `<from> -> <to>` lines. The engine's java-class-edges command must print the same edges.
set -e
here="$(cd "$(dirname "$0")" && pwd)"; tests="$here/../../tests"; fixtures="$tests/fixtures/class-edges"
rm -rf "$fixtures/classes"; mkdir -p "$fixtures/classes"
sources="$(mktemp)"
find "$fixtures/src" -name '*.java' | sort > "$sources"
JAVA_TOOL_OPTIONS= _JAVA_OPTIONS= "$JAVA_HOME/bin/javac" -nowarn -proc:none --release 21 -d "$fixtures/classes" @"$sources"
rm -f "$sources"
JAVA_TOOL_OPTIONS= _JAVA_OPTIONS= "$JAVA_HOME/bin/jdeps" -verbose:class -filter:none "$fixtures/classes" 2> /dev/null \
  | grep -E '^ +[^ ]+ +-> +[^ ]+' | awk '{print $1 " -> " $3}' | LC_ALL=C sort -u > "$tests/expected/class-edges.txt"

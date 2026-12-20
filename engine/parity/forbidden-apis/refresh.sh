#!/bin/bash
# refresh.sh : compiles the fixtures of tests/fixtures/forbidden-apis with the javac of JAVA_HOME (JDK 21), runs
# forbiddenapis 3.10 (the jar of Maven Central, or FORBIDDENAPIS_JAR) on them with nitpicker's arguments
# (`-d <classes> -c <library classes> -f <signatures> --allowmissingclasses`) and writes what it reports to
# tests/expected/forbidden-apis-<case>.txt: the `ERROR:` lines of each class, classes in name order (the tool's own
# order is that of a hash map). `shipped` runs nitpicker's own signatures file, `nodebug` is `shipped` compiled
# with `-g:none` (no line numbers, no source file), `kinds` runs its own signatures file with every signature kind.
set -e
here="$(cd "$(dirname "$0")" && pwd)"; tests="$here/../../tests"; fixtures="$tests/fixtures/forbidden-apis"
javac="$JAVA_HOME/bin/javac"; java="$JAVA_HOME/bin/java"; work="$(mktemp -d)"
jar="${FORBIDDENAPIS_JAR:-$work/forbiddenapis-3.10.jar}"
if [ ! -f "$jar" ]; then
  for try in 1 2 3 4 5; do
    curl -sSfL -o "$jar" https://repo1.maven.org/maven2/de/thetaphi/forbiddenapis/3.10/forbiddenapis-3.10.jar && [ "$(stat -c %s "$jar")" -gt 100000 ] && break
    sleep $((try * 20))
  done
fi
shipped_signatures="$here/../../../languages/java/gradle/rules/forbidden-apis.txt"
compile() { # <case> <output folder> <javac debug flag> <class path>; lib.Gone is compiled against and then removed
  rm -rf "$2"; mkdir -p "$2"
  find "$fixtures/$1/src" -name '*.java' | sort > "$work/$1.sources"
  JAVA_TOOL_OPTIONS= "$javac" -nowarn -proc:none --release 21 "$3" -cp "$4" -d "$2" @"$work/$1.sources" 2>&1 | grep -v '^Note:' || true
}
check() { # <case> <classes> <signatures> <library classes> <expected name>
  JAVA_TOOL_OPTIONS= "$java" -cp "$jar" de.thetaphi.forbiddenapis.cli.CliMain -d "$2" -c "$4" -f "$3" --allowmissingclasses \
    > "$work/$1.out" 2> "$work/$1.err" || true
  python3 "$here/normalize.py" "$work/$1.err" > "$tests/expected/forbidden-apis-$5.txt"
}
library="$fixtures/shipped/library"
rm -rf "$library"; mkdir -p "$library"
JAVA_TOOL_OPTIONS= "$javac" -nowarn -proc:none --release 21 -d "$library" "$fixtures"/shipped/library-src/lib/*.java
compile shipped "$fixtures/shipped/classes" -g "$library"
compile shipped "$fixtures/shipped/classes-nodebug" -g:none "$library"
compile kinds "$fixtures/kinds/classes" -g "$library"
rm "$library/lib/Gone.class"
check shipped "$fixtures/shipped/classes" "$shipped_signatures" "$library" shipped
check shipped "$fixtures/shipped/classes-nodebug" "$shipped_signatures" "$library" nodebug
check kinds "$fixtures/kinds/classes" "$fixtures/kinds/signatures.txt" "$library" kinds

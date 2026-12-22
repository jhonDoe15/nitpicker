#!/bin/bash
# lint.sh : compiles each folder of tests/fixtures/javac-lint with the javac of JAVA_HOME (or the one on the path) and
# writes its `-Xlint:rawtypes,unchecked,deprecation,removal,cast` warnings, with the categories javac keeps on by
# default, as [file, line, rule, text] rows to tests/expected/javac-lint.json for javac 21, javac-lint-<major>.json
# for another major.
# A folder whose name starts with `release<N>` compiles with `--release <N>`, the others with the javac's own major.
# Folders that need release 21 (NEEDS_21) are left out for an older javac.
set -e
here="$(cd "$(dirname "$0")" && pwd)"; tests="$here/../../tests"; work="$(mktemp -d)"
javac="${JAVA_HOME:+$JAVA_HOME/bin/}javac"
major="$("$javac" -version 2>&1 | sed -nE 's/^javac (1\.)?([0-9]+).*/\2/p')"
expected="$tests/expected/javac-lint.json"; [ "$major" = 21 ] || expected="$tests/expected/javac-lint-$major.json"
NEEDS_21="members"
for case in "$tests"/fixtures/javac-lint/*/; do
  name="$(basename "$case")"; mkdir -p "$work/$name"
  if [ "$major" -lt 21 ] && [[ " $NEEDS_21 " == *" $name "* ]]; then continue; fi
  release="$major"; case "$name" in release[0-9]*) release="$(echo "$name" | sed -E 's/^release([0-9]+).*/\1/')" ;; esac
  find "$case" -name '*.java' | sort > "$work/$name.sources"
  (cd "$case" && "$javac" -J-Duser.language=en --release "$release" -Xlint:rawtypes,unchecked,deprecation,removal,cast -Xmaxwarns 100000 \
    -implicit:none -d "$work/$name" @"$work/$name.sources" 2>&1 || true) | sed "s|^$case||; s|^|$name/|" >> "$work/warnings.txt"
done
python3 - "$work/warnings.txt" > "$expected" <<'PY'
import json, re, sys
rows = []
for line in open(sys.argv[1]):
    m = re.match(r'^(.+\.java):(\d+): warning: \[([\w-]+)\] (.+)$', line.rstrip('\n'))
    if m:
        rows.append([m.group(1), int(m.group(2)), m.group(3), m.group(4)])
print('[\n' + ',\n'.join(json.dumps(r) for r in rows) + '\n]')
PY
rm -rf "$work"

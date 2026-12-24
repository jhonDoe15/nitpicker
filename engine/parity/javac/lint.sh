#!/bin/bash
# lint.sh : compiles each folder of tests/fixtures/javac-lint with the javac of JAVA_HOME (or the one on the path) and
# writes its `-Xlint:rawtypes,unchecked,deprecation,removal,cast` warnings, with the categories javac keeps on by
# default, as [file, line, rule, text] rows to tests/expected/javac-lint.json for javac 21, javac-lint-<major>.json
# for another major.
# A folder whose name starts with `release<N>` compiles with `--release <N>`, the others with the javac's own major.
# Folders that need release 21 (NEEDS_21) are left out for an older javac.
#
# lint.sh --lombok lombok.jar : compiles only the `lombok` folder, which the other mode leaves out, with that Lombok on
# the processor path, and writes its rows to tests/expected/javac-lint-lombok.json. As nitpicker's own lint compile
# does (languages/java/builds/lint/lint-output.mts), it drops a warning whose caret is at a Lombok annotation and
# keeps a warning printed twice once. The classes of that compile go to tests/fixtures/javac-lint-lombok-classes, where
# the engine reads what Lombok wrote, as it does from the class directory of a build.
set -e
lombok=""; [ "$1" = --lombok ] && lombok="$(realpath "$2")"
here="$(cd "$(dirname "$0")" && pwd)"; tests="$here/../../tests"; work="$(mktemp -d)"
javac="${JAVA_HOME:+$JAVA_HOME/bin/}javac"
major="$("$javac" -version 2>&1 | sed -nE 's/^javac (1\.)?([0-9]+).*/\2/p')"
expected="$tests/expected/javac-lint.json"; [ "$major" = 21 ] || expected="$tests/expected/javac-lint-$major.json"
[ -z "$lombok" ] || expected="$tests/expected/javac-lint-lombok.json"
NEEDS_21="members"
for case in "$tests"/fixtures/javac-lint/*/; do
  name="$(basename "$case")"; mkdir -p "$work/$name"
  if [ "$name" = lombok ]; then [ -n "$lombok" ] || continue; elif [ -n "$lombok" ]; then continue; fi
  if [ "$major" -lt 21 ] && [[ " $NEEDS_21 " == *" $name "* ]]; then continue; fi
  release="$major"; case "$name" in release[0-9]*) release="$(echo "$name" | sed -E 's/^release([0-9]+).*/\1/')" ;; esac
  find "$case" -name '*.java' | sort > "$work/$name.sources"
  (cd "$case" && "$javac" -J-Duser.language=en --release "$release" -Xlint:rawtypes,unchecked,deprecation,removal,cast -Xmaxwarns 100000 \
    ${lombok:+-cp "$lombok" -processorpath "$lombok"} -implicit:none -d "$work/$name" @"$work/$name.sources" 2>&1 || true) | sed "s|^$case||; s|^|$name/|" >> "$work/warnings.txt"
done
python3 - "$work/warnings.txt" "$lombok" "$tests/fixtures/javac-lint" > "$expected" <<'PY'
import json, os, re, sys
lines = open(sys.argv[1]).read().split('\n')
heads = [(at, re.match(r'^(.+\.java):(\d+): warning: \[([\w-]+)\] (.+)$', line)) for at, line in enumerate(lines)]
rows, printed = [], set()

def at_lombok(file, source, caret):
    annotation = re.match(r'@\s*([\w.]+)', source[caret.index('^'):]) if '^' in caret else None
    if not annotation:
        return False
    imported = re.findall(r'^\s*import\s+([\w.]+?)\.(\w+|\*)\s*;', open(os.path.join(sys.argv[3], file)).read(), re.M)
    simple = annotation.group(1).split('.')[0]
    owners = [owner for owner, name in imported if name == simple]
    of_lombok = lambda owner: (owner + '.').startswith('lombok.')
    wildcard = any(name == '*' and of_lombok(owner) for owner, name in imported)
    return annotation.group(1).startswith('lombok.') or any(map(of_lombok, owners)) or (wildcard and not owners)

for at, m in heads:
    if not m:
        continue
    if sys.argv[2]:
        block = '\n'.join(lines[at:at + 3])
        if block in printed or at_lombok(m.group(1), lines[at + 1], lines[at + 2]):
            continue
        printed.add(block)
    rows.append([m.group(1), int(m.group(2)), m.group(3), m.group(4)])
print('[\n' + ',\n'.join(json.dumps(r) for r in rows) + '\n]')
PY
if [ -n "$lombok" ]; then
  classes="$tests/fixtures/javac-lint-lombok-classes"; rm -rf "$classes"; cp -r "$work/lombok" "$classes"
fi
rm -rf "$work"

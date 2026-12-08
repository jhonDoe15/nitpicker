#!/usr/bin/env bash
# Compares the engine's class reader and frame analysis with ASM on the same class files.
#
#   compare.sh <folder with the asm, asm-tree and asm-analysis jars> <engine binary> <jar, folder or class file>...
#
# Prints, for the source-value and the basic interpreter, with and without stack map frames: how many classes both
# sides printed, the classes whose text differs (with the first differing lines), and the methods refused for
# jsr/ret. Exit 1 when a class differs. Needs a JDK 17 or newer.
set -euo pipefail
asm=$1
engine=$2
shift 2
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
classpath=$(printf '%s:' "$asm"/asm-[0-9]*.jar "$asm"/asm-tree-*.jar "$asm"/asm-analysis-*.jar)
javac -cp "$classpath" -d "$work/classes" "$here/Dump.java"
status=0
for mode in "--interpreter source" "--interpreter basic" "--interpreter source --skip-frames"; do
  # shellcheck disable=SC2086
  java -cp "$classpath$work/classes" Dump --digest $mode "$@" > "$work/asm.txt" 2> "$work/asm.err"
  # shellcheck disable=SC2086
  "$engine" bytecode-dump --digest $mode "$@" > "$work/engine.txt" 2> "$work/engine.err"
  different=$(diff "$work/asm.txt" "$work/engine.txt" | grep -c '^[<>]' || true)
  refused=$(grep -c ' refused ' "$work/engine.err" || true)
  echo "$mode: $(wc -l < "$work/asm.txt") classes, $different differing lines, $refused methods refused for jsr/ret"
  if ! diff <(grep ' refused ' "$work/asm.err" || true) <(grep ' refused ' "$work/engine.err" || true) > /dev/null; then
    echo "  the two sides refuse different methods"
    status=1
  fi
  if [ "$different" != 0 ]; then
    status=1
    first=$(diff "$work/asm.txt" "$work/engine.txt" | grep '^[<>]' | head -1 | awk '{print $3}')
    echo "  first differing class: $first"
    # shellcheck disable=SC2086
    diff <(java -cp "$classpath$work/classes" Dump $mode --only "$first" "$@" 2> /dev/null) \
      <("$engine" bytecode-dump $mode --only "$first" "$@" 2> /dev/null) | head -20 || true
  fi
done
grep ' refused ' "$work/engine.err" || true
exit $status

import { chmodSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';

const EXECUTABLE_MODE = 0o755;
const SCRIPT = `#!/bin/sh
echo "$*" > "$0.arguments"
while [ $# -gt 0 ]; do
  case "$1" in
    --files) files="$2" ;;
    --out) out="$2" ;;
    --left) left="$2" ;;
    --replace) replace=yes ;;
  esac
  shift
done
: > "$out"
: > "$left"
while IFS= read -r file; do
  if [ "$replace" = yes ]; then echo engine > "$file"; fi
  case "$file" in
    *Left.java) echo "$file" >> "$left" ;;
    *) echo "$file" >> "$out" ;;
  esac
done < "$files"
`;

/** The arguments of the last call of the engine that stands in this folder, without its name and the paths. */
export function engineFlags(directory: string): string[] {
  const file = path.join(directory, 'fake-format-engine.arguments');
  const words = readFileSync(file, 'utf8').trim().split(' ');
  return words.slice(1).filter((word) => !path.isAbsolute(word));
}

/** An engine that answers for each file but the ones named `…Left.java`, which it has begun to write. */
export function fakeFormatEngine(directory: string): { readonly NITPICKER_ENGINE: string } {
  const engine = path.join(directory, 'fake-format-engine');
  writeFileSync(engine, SCRIPT);
  chmodSync(engine, EXECUTABLE_MODE);
  return { NITPICKER_ENGINE: engine };
}

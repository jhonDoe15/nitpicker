import { chmodSync, mkdtempSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { probeBinary } from '../../../../../../core/tooling/native-binary/probe.mts';
import {
  realTemporaryDirectory,
  trackTemporaryPath,
} from '../../../../../../core/tooling/temporary-files.mts';

const EXECUTABLE_MODE = 0o755;
const CHILD_PIDS_SCRIPT = `#!/bin/sh
if [ "$1 $2 $3 $4" != "-o pid --no-headers --ppid" ]; then
  PATH=\${PATH#*:}
  exec ps "$@"
fi
parent=$5
found=1
for file in /proc/[0-9]*/stat; do
  read -r line 2>/dev/null < "$file" || continue
  set -- \${line##*) }
  if [ "$2" = "$parent" ]; then
    pid=\${file#/proc/}
    echo "\${pid%/stat}"
    found=0
  fi
done
exit "$found"
`;

type Environment = Readonly<Record<string, string | undefined>>;

export function listsChildProcesses(command: string): boolean {
  return probeBinary(command, ['-o', 'pid', '--no-headers', '--ppid', String(process.pid)]).usable;
}

export function standInFolder(): string {
  const folder = trackTemporaryPath(
    mkdtempSync(path.join(realTemporaryDirectory(), 'nitpicker-ps-')),
  );
  const file = path.join(folder, 'ps');
  writeFileSync(file, CHILD_PIDS_SCRIPT);
  chmodSync(file, EXECUTABLE_MODE);
  return folder;
}

export function withProcessListing(
  environment: Environment,
  {
    platform = process.platform,
    listed = () => listsChildProcesses('ps'),
  }: { readonly platform?: string; readonly listed?: () => boolean } = {},
): Readonly<Record<string, string>> {
  const given = Object.fromEntries(
    Object.entries(environment).flatMap(([name, value]) =>
      value === undefined ? [] : [[name, value]],
    ),
  );
  if (platform !== 'linux' || listed()) {
    return given;
  }
  const searched = given['PATH'] ?? process.env['PATH'] ?? '';
  return { ...given, PATH: [standInFolder(), searched].join(path.delimiter) };
}

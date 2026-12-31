import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { vi } from 'vitest';

export function tracedGit(
  temporaryRoot: (prefix: string) => string,
  wanted: RegExp,
): () => string[] {
  const file = path.join(temporaryRoot('nitpicker-git-trace-'), 'trace.txt');
  writeFileSync(file, '');
  vi.stubEnv('GIT_TRACE', file);
  return () =>
    readFileSync(file, 'utf8')
      .split(/\r?\n/u)
      .filter((line) => wanted.test(line));
}

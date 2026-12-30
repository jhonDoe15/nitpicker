import path from 'node:path';

const NOT_NORMALIZED = /\\|\/\/|(?:^|\/)\.{1,2}(?:\/|$)|^$/u;

export function normalizeGitPath(value: string): string {
  if (!NOT_NORMALIZED.test(value)) {
    return value;
  }
  return path.posix.normalize(value.replaceAll('\\', '/')).replace(/^\.\//, '');
}

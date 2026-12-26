import { existsSync, realpathSync } from 'node:fs';
import path from 'node:path';

export function containedPath(
  root: string,
  relative: string,
  {
    includeRoot,
    outside,
  }: {
    readonly includeRoot?: true;
    readonly outside: (relative: string) => string;
  },
): string {
  const full = path.resolve(root, relative);
  const prefix = root.endsWith(path.sep) ? root : root + path.sep;
  if (!(full === root ? includeRoot : full.startsWith(prefix))) {
    throw new Error(outside(relative));
  }
  return full;
}

export function insideFolder(root: string, relative: string, label: string): string {
  return containedPath(path.resolve(root), relative, {
    outside: (outside) => `${label} ${outside} is outside ${root}`,
  });
}

export function isInsideDirectory(parent: string, directory: string): boolean {
  const relative = path.relative(parent, directory);
  return relative === '' || !(relative.startsWith('..') || path.isAbsolute(relative));
}

export function isOutsideDirectory(parent: string, directory: string): boolean {
  const relative = path.relative(parent, directory);
  return relative !== '' && (relative.startsWith('..') || path.isAbsolute(relative));
}

export function realPath(file: string): string {
  return existsSync(file) ? realpathSync.native(file) : file;
}

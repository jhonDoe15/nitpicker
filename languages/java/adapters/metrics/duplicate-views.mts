import { existsSync } from 'node:fs';
import path from 'node:path';

export function existingRoot(projectRoot: string, root: string): boolean {
  const base = path.resolve(projectRoot);
  const full = path.resolve(base, root);
  if (full === base) {
    return existsSync(base);
  }
  if (!full.startsWith(base + path.sep)) {
    return false;
  }
  return existsSync(full);
}

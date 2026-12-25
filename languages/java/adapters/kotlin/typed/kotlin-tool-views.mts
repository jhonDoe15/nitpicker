import { existsSync } from 'node:fs';
import { resolveInside } from '../../../../../shared/conventions/read-inside.mts';

export function existingInside(root: string, files: readonly string[]): string[] {
  return files
    .map((file) => resolveInside(root, file))
    .flatMap((file) => (file !== undefined && existsSync(file) ? [file] : []));
}

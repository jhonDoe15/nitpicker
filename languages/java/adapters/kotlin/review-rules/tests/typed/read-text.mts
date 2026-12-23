import { readInside } from '../../../../../../../shared/conventions/read-inside.mts';

export function readText(root: string, relative: string): string | undefined {
  return readInside(root, relative, 'utf8');
}

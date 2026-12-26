import { readInside as untypedReadInside } from '../../../../../shared/conventions/read-inside.mts';
import { largest as untypedLargest } from '../../../../../shared/lists/items.mjs';

export function readInside(root: string, relative: string, encoding: 'utf8'): string | undefined {
  const text = untypedReadInside(root, relative, encoding);
  return typeof text === 'string' ? text : undefined;
}

export const largest: (values: readonly number[]) => number = untypedLargest;

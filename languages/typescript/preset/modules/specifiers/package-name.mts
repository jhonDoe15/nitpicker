import { textOf } from '../../../../../shared/values/readers.mts';

export function packageName(specifier: string): string {
  const parts = specifier.split('/');
  return specifier.startsWith('@') ? parts.slice(0, 2).join('/') : textOf(parts[0]);
}

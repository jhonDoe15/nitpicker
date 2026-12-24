import type { Mode } from '../model';

export function cost(mode: Mode): string {
  if (mode === 'fast' || mode === 'slow') {
    return 'paid';
  }
  return 'free';
}

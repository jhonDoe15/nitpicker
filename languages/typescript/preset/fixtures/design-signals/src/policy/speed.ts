import type { Mode } from '../model';

export function speed(mode: Mode): number {
  if (mode === 'fast' || mode === 'slow') {
    return 1;
  }
  return 0;
}

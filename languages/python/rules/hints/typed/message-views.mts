import type { HintData } from '../hint-types.mts';

export function hintText(data: HintData, key: string): string {
  return String(data[key] ?? '');
}

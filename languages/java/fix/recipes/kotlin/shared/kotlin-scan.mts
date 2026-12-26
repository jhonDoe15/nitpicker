import type { Span } from '../../../../adapters/near-duplicates/extract-types.mts';
import type { Scanned } from '../../../../adapters/kotlin/scan/typed/scan-shapes.mts';

export type KotlinEdit = Span & { readonly text: string };

export type ScannedKotlin = Scanned;

export type KotlinFound = {
  readonly rule?: string;
  readonly offset: number;
  readonly alsoOffsets?: readonly number[];
  readonly edits: readonly KotlinEdit[];
};

const PAREN_STEP: Readonly<Record<string, number>> = { ')': 1, '(': -1 };

export function matchingOpenParen(code: string, close: number): number {
  let depth = 0;
  for (const [offset, character] of code
    .slice(0, close + 1)
    .split('')
    .reverse()
    .entries()) {
    depth += PAREN_STEP[character] ?? 0;
    if (depth === 0) {
      return close - offset;
    }
  }
  return -1;
}

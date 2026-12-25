import { describe, expect, it } from 'vitest';
import { normalizeStructure } from '../repository.mts';

const HINT = /\. Code you move to domain\/ must be pure: /u;

function hintsFor(source: string, sourceRoots?: readonly string[]): boolean[] {
  const report = {
    functions: [{ source, function: 'big', start: 1, end: 90, lines: 60, statements: 16 }],
  };
  return normalizeStructure(report, 'structure', sourceRoots)
    .filter(({ classification }) => classification === 'enforceable')
    .map(({ message }) => HINT.test(message));
}

describe('what domain/ asks for, in the message of a function that is too big', () => {
  it.each([
    ['src/main/features/cart/adapters/checkout.ts', ['src']],
    ['web/main/features/cart/index.ts', ['src', 'web']],
  ])('is named where code can move to domain/: %s', (source, sourceRoots) => {
    expect(hintsFor(source, sourceRoots)).toEqual([true, true]);
  });

  it.each([
    ['src/main/features/cart/domain/checkout.ts', ['src']],
    ['src/main/features/checkout.ts', ['src']],
    ['src/main/shared/checkout.ts', ['src']],
    ['src/legacy/main/features/cart/checkout.ts', ['src']],
    ['src/main/features/cart/checkout.ts', undefined],
  ])('is left out where the domain/ rules do not apply: %s', (source, sourceRoots) => {
    expect(hintsFor(source, sourceRoots)).toEqual([false, false]);
  });
});

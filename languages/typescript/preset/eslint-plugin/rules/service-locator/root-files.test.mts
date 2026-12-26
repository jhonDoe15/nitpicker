import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { isRootFile } from './root-files.mts';

const PYTHON_ROOTS = new URL('../../../../../python/rules/environment/roots.py', import.meta.url);

function pythonEntryStems(): string[] {
  const block = /ENTRY_STEMS = \{([^}]*)\}/u.exec(readFileSync(PYTHON_ROOTS, 'utf8'))?.at(1);
  if (block === undefined) {
    throw new Error('ENTRY_STEMS is missing from roots.py');
  }
  return [...block.matchAll(/"([^"]+)"/gu)].map(([, stem]) => stem ?? '');
}

describe('the files where services may be looked up', () => {
  it('name the option when the composition root pattern is not a regular expression', () => {
    const message =
      'nitpicker/no-service-locator: the "compositionRootPattern" option "(" is not a valid regular expression (Invalid regular expression: /(?:(?:^|/)(?:main/(?:(?:main|server|composition-root)\\.[cm]?[jt]sx?|composition-root/.+)|src/(?:main|server|composition-root)\\.[cm]?[jt]sx?)$)|(?:()/: Unterminated group). Fix the pattern in the rule options.';

    expect(() => isRootFile('src/orders.ts', [{ compositionRootPattern: '(' }])).toThrow(message);
  });

  it('are the entry files Python treats as composition roots, outside domain/', () => {
    const stems = pythonEntryStems().filter((stem) => stem !== '__main__');

    expect(stems.filter((stem) => !isRootFile(`/p/src/${stem}.ts`, []))).toEqual([]);
    expect([
      isRootFile('/p/src/features/orders/domain/app.ts', []),
      isRootFile('/p/src/orders.ts', []),
    ]).toEqual([false, false]);
  });
});

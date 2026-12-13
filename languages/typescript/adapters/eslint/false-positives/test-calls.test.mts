import { describe, expect, it } from 'vitest';
import { keptNeedles } from './test-support/reports.mts';

const UNBOUND = '@typescript-eslint/unbound-method';

const STORE = `interface Store { save(item: string): void }
const store: Store = { save: vi.fn() };
`;

describe('unbound-method in tests', () => {
  it('drops methods only inspected by expect or mocked', () => {
    const source = `${STORE}expect(store.save).toHaveBeenCalledTimes(1);
vi.mocked(store.save).mockReturnValue(undefined);
jest.mocked(store.save as Store['save']);
`;
    const reports = [
      { needle: 'store.save', occurrence: 0 },
      { needle: 'store.save', occurrence: 1 },
      { needle: 'store.save', occurrence: 2 },
    ];
    expect(keptNeedles('src/store.test.ts', source, UNBOUND, reports)).toStrictEqual([]);
  });

  it('keeps detached methods and methods passed to other calls', () => {
    const source = `${STORE}const detached = store.save;
setTimeout(store.save, 0);
expect(wrap(store.save)).toBe(1);
`;
    const reports = [
      { needle: 'store.save', occurrence: 0 },
      { needle: 'store.save', occurrence: 1 },
      { needle: 'store.save', occurrence: 2 },
    ];
    expect(keptNeedles('src/store.test.ts', source, UNBOUND, reports)).toHaveLength(3);
  });

  it('keeps expect arguments outside test files', () => {
    const source = `${STORE}expect(store.save).toHaveBeenCalled();\n`;
    expect(
      keptNeedles('src/store.ts', source, UNBOUND, [{ needle: 'store.save' }]),
    ).toStrictEqual(['store.save']);
  });
});

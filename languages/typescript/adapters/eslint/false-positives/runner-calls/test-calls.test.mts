import { describe, expect, it } from 'vitest';
import { keptNeedles } from '../test-support/reports.mts';

const UNBOUND = '@typescript-eslint/unbound-method';

const STORE = `interface Store { save(item: string): void }
const store: Store = { save: vi.fn() };
`;

describe('unbound-method in tests', () => {
  it('drops methods only inspected by expect or mocked', () => {
    const source = `${STORE}expect(store.save).toHaveBeenCalledTimes(1);
vi.mocked(store.save).mockReturnValue(undefined);
jest.mocked(store.save as Store['save']);
expect(store['save']).toHaveBeenCalled();
`;
    const reports = [
      { needle: 'store.save', occurrence: 0 },
      { needle: 'store.save', occurrence: 1 },
      { needle: 'store.save', occurrence: 2 },
      { needle: "store['save']" },
    ];
    expect(keptNeedles('src/store.test.ts', source, UNBOUND, reports)).toStrictEqual([]);
  });

  it('keeps detached methods and methods passed to other calls', () => {
    const source = `${STORE}const detached = store.save;
setTimeout(store.save, 0);
expect(wrap(store.save)).toBe(1);
expect(1, store.save).toBe(1);
inspect()(store.save);
`;
    const reports = [
      { needle: 'store.save', occurrence: 4 },
      { needle: 'store.save', occurrence: 0 },
      { needle: 'store.save', occurrence: 1 },
      { needle: 'store.save', occurrence: 2 },
      { needle: 'store.save', occurrence: 3 },
    ];
    expect(keptNeedles('src/store.test.ts', source, UNBOUND, reports)).toHaveLength(5);
  });

  it('keeps expect arguments outside test files', () => {
    const source = `${STORE}expect(store.save).toHaveBeenCalled();\n`;
    expect(keptNeedles('src/store.ts', source, UNBOUND, [{ needle: 'store.save' }])).toStrictEqual([
      'store.save',
    ]);
  });
});

describe('require in module factories', () => {
  const RULE = '@typescript-eslint/no-require-imports';

  it('drops require inside a jest.mock or vi.mock factory', () => {
    const source = `jest.mock('./client', () => {
  const React = require('react');
  return { Client: () => React.createElement('div') };
});
vi.doMock('./other', async () => ({ value: require('./value') }));
jest.isolateModules(() => { require('./fresh'); });
`;
    const reports = [
      { needle: "require('react')" },
      { needle: "require('./value')" },
      { needle: "require('./fresh')" },
    ];
    expect(keptNeedles('src/client.test.ts', source, RULE, reports)).toStrictEqual([]);
  });

  it('keeps require at module level and in other callbacks', () => {
    const source = `const legacy = require('./legacy');
jest.mock(require('./path'));
describe('x', () => { require('./inside'); });
const lazy = () => require('./lazy');
wrapper()(() => require('./wrapped'));
`;
    const reports = [
      { needle: "require('./lazy')" },
      { needle: "require('./wrapped')" },
      { needle: "require('./legacy')" },
      { needle: "require('./path')" },
      { needle: "require('./inside')" },
    ];
    expect(keptNeedles('src/client.test.ts', source, RULE, reports)).toHaveLength(5);
  });
});

describe('expect-expect with expected type errors', () => {
  it('drops a test whose callback asserts with @ts-expect-error', () => {
    const source = `it('rejects unknown ids', () => {
  const id = ref<string>('a');
  // @ts-expect-error unknown field
  id.nonexistent;
});
`;
    expect(
      keptNeedles('src/ref.test.ts', source, 'vitest/expect-expect', [{ needle: 'it' }]),
    ).toStrictEqual([]);
  });

  it('keeps a test without assertions or with the text only in a string', () => {
    const source = `it('does nothing', () => {
  const text = '// @ts-expect-error not a comment';
  run(text);
});
test('later', () => { run(); }); // @ts-expect-error after the callback
const lonely = 1;
`;
    const reports = [{ needle: 'it' }, { needle: 'test' }, { needle: 'lonely' }];
    expect(keptNeedles('src/ref.test.ts', source, 'jest/expect-expect', reports)).toHaveLength(3);
  });
});

describe('node:test describe with options', () => {
  const RULE = 'node-test/valid-describe-callback';
  const TEXT = 'Second argument must be function';

  it('drops describe(name, options, fn)', () => {
    const source = `describe('transport', { concurrency: true }, () => {
  it('connects', () => {});
});
describe('shared', options, function () {});
`;
    const reports = [
      { needle: "'transport', { concurrency: true }, () => {", text: TEXT },
      { needle: "'shared'", text: TEXT },
    ];
    expect(keptNeedles('test/transport.test.ts', source, RULE, reports)).toStrictEqual([]);
  });

  it('keeps calls without a callback or with a non-object second argument', () => {
    const source = `describe('transport', { concurrency: true });
describe('transport', 'not a function');
describe('transport', 'also not', () => {});
`;
    const reports = [
      { needle: "'transport'", occurrence: 0, text: TEXT },
      { needle: "'transport'", occurrence: 1, text: TEXT },
      { needle: "'transport'", occurrence: 2, text: TEXT },
    ];
    expect(keptNeedles('test/transport.test.ts', source, RULE, reports)).toHaveLength(3);
  });
});

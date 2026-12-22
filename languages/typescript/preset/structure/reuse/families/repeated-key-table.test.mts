import { describe, expect, it } from 'vitest';
import { familyFixture as fixture } from '../../test-support/family-fixtures.mts';
import { type ProjectFiles, ruleFindings } from '../../test-support/reuse-project.mts';

const keyTables = ruleFindings('repeated-key-table');

const KEYS = ['alpha', 'beta', 'gamma', 'delta'];

function tables(head: string, rest: (index: number) => string): ProjectFiles {
  const others = [0, 1, 2, 3].map((index): [string, string] => [
    `src/t${String(index)}/t.ts`,
    rest(index),
  ]);
  return Object.fromEntries([['src/head/head.ts', head], ...others]);
}

function plain(name: string, keys: readonly string[], typed = ''): string {
  return `export const ${name}${typed} = {\n${keys.map((key) => `  ${key}: 1,\n`).join('')}};\n`;
}

function gapNames(files: ProjectFiles): (string | undefined)[] {
  return keyTables(files).map(({ symbol }) => symbol);
}

describe('repeated-key-table limits', () => {
  it('reads string, accessor and method keys and the tables nested in a table', () => {
    const full = (index: number) =>
      `export const T${String(index)} = {\n  alpha() { return 1; },\n  'beta': () => [1, (2)],\n` +
      `  get gamma() { return 3; },\n  async delta(value: number) { return { inner: value }; },\n};\n`;
    const nested = (index: number) =>
      `export const N${String(index)} = { first: { alpha: 1, beta: 2, gamma: 3, delta: 4 } };\n`;
    const files = tables(
      `${plain('HEAD', KEYS.slice(0, 3))}export const OUTER = { inner: { alpha: 1, beta: 2, gamma: 3 } };\n`,
      (index) => `${full(index)}${nested(index)}`,
    );

    expect(gapNames(files)).toEqual(['HEAD', 'OUTER.inner']);
  });

  it('reads shorthand keys and leaves out records whose values differ in kind', () => {
    const shorthand = (index: number) =>
      'const alpha = 1, beta = 2, gamma = 3, delta = 4;\n' +
      `export const T${String(index)} = { alpha, beta, gamma, delta };\n`;
    const head = [
      "export const RECORD = { alpha: 'a', beta: 2, gamma: true };",
      'export const SHORT = { alpha, beta, gamma };',
      "export const SYMBOLS = { '(': 1, beta: 2, gamma: 3 };",
      'const alpha = 1, beta = 2, gamma = 3;',
    ].join('\n');

    expect(gapNames(tables(head, shorthand))).toEqual(['SHORT']);
  });

  it('leaves out tables the compiler checks and tables with computed keys', () => {
    const files = tables(
      [
        "type Key = 'alpha' | 'beta' | 'gamma' | 'delta';",
        plain('CHECKED', KEYS.slice(0, 3), ': Readonly<Record<Key, number>>'),
        `export const MAPPED: { [K in Key]?: number } = { alpha: 1, beta: 2, gamma: 3 };`,
        `export const SATISFIES = { alpha: 1, beta: 2, gamma: 3 } satisfies Partial<Record<Key, number>>;`,
        `export const COMPUTED = { ['alpha']: 1, beta: 2, gamma: 3 };`,
        `export const SHAPED: { alpha: number } = { alpha: 1, beta: 2, gamma: 3 } as const;`,
      ].join('\n'),
      (index) => plain(`T${String(index)}`, KEYS),
    );

    expect(gapNames(files)).toEqual(['SATISFIES', 'SHAPED']);
  });

  it('leaves out a table that misses more than two keys of the set', () => {
    const files = tables(plain('WIDE', KEYS.slice(0, 3)), (index) =>
      plain(`T${String(index)}`, [...KEYS, 'epsilon', 'zeta']),
    );

    expect(gapNames(files)).toEqual([]);
  });

  it('counts tables whose values differ in kind as spelling out the set', () => {
    const mixed = (index: number) =>
      `export const T${String(index)} = { alpha: 'a', beta: 2, gamma: true, delta: null };\n`;

    expect(gapNames(tables(plain('HEAD', KEYS.slice(0, 3)), mixed))).toEqual(['HEAD']);
  });

  it('skips generic arguments in values and reads wide record keys and letters of any script', () => {
    const files = tables(
      [
        'export const GENERIC = { alpha: new Map<string, number>(), beta: f<A, B>(1), gamma: x as Set<C> };',
        'export const WIDE: Record<string | number, number> = { alpha: 1, beta: 2, gamma: 3 };',
        "export const ACCENTED = { 'été': 1, beta: 2, gamma: 3 };",
        'export const EMPTY = {} as { alpha: string, beta: string, gamma: string };',
      ].join('\n'),
      (index) =>
        plain(`T${String(index)}`, KEYS) +
        `export const E${String(index)} = { 'été': 1, beta: 2, gamma: 3, delta: 4 };\n`,
    );

    expect(gapNames(files)).toEqual(['ACCENTED', 'GENERIC', 'WIDE']);
  });

  it('needs four other modules that spell out the set', () => {
    const files = tables(plain('HEAD', KEYS.slice(0, 3)), (index) =>
      index === 0
        ? plain('OTHER', ['alpha', 'beta', 'gamma', 'omega'])
        : plain(`T${String(index)}`, KEYS),
    );

    expect(gapNames(files)).toEqual([]);
  });
});

function setModules(prefix: string, keys: readonly string[], count: number): ProjectFiles {
  return Object.fromEntries(
    Array.from({ length: count }, (_, index): [string, string] => [
      `src/${prefix}${String(index)}/t.ts`,
      plain(`${prefix.toUpperCase()}${String(index)}`, keys),
    ]),
  );
}

function headGap(files: ProjectFiles): string | undefined {
  const [message] = keyTables({ 'src/head/head.ts': plain('HEAD', KEYS.slice(0, 3)), ...files })
    .filter(({ symbol }) => symbol === 'HEAD')
    .map(({ message: text }) => text);
  const found = /in (?<others>\d+) other modules.*but has no `(?<missing>[^`]+)`\./u.exec(
    message ?? '',
  );
  return `${String(found?.groups?.['others'])}|${String(found?.groups?.['missing'])}`;
}

describe('repeated-key-table with several sets of keys', () => {
  const FOUR = [...KEYS];
  const FIVE = [...KEYS, 'epsilon'];
  const OTHER = [...KEYS.slice(0, 3), 'omega'];

  it.each([
    [
      'a later set with more modules',
      setModules('a', FOUR, 4),
      setModules('b', OTHER, 5),
      '5',
      'omega',
    ],
    [
      'an earlier set with more modules',
      setModules('a', OTHER, 5),
      setModules('b', FOUR, 4),
      '5',
      'omega',
    ],
    [
      'a later set that misses fewer keys',
      setModules('a', FIVE, 4),
      setModules('b', FOUR, 4),
      '4',
      'delta',
    ],
    [
      'an earlier set that misses fewer keys',
      setModules('a', FOUR, 4),
      setModules('b', FIVE, 4),
      '4',
      'delta',
    ],
  ])('prefers %s', (_, first, second, others, missing) => {
    expect(headGap({ ...first, ...second })).toBe(`${others}|${missing}`);
  });
});

describe('repeated-key-table', () => {
  it('reports the tables that miss a key the other tables spell out', () => {
    const findings = keyTables(fixture('key-tables'));

    expect(findings.map(({ path: file, symbol }) => [file, symbol])).toEqual([
      ['src/catalog/catalog.ts', 'CATALOG_TITLES'],
      ['src/partial/partial.ts', 'PARTIAL_TITLES'],
    ]);
    expect(findings[0]?.message.split(' If this is intended')[0]).toBe(
      [
        '`CATALOG_TITLES` is keyed by the same names as tables in 4 other modules',
        '(src/commands/commands.ts, src/flags/flags.ts, src/folders/folders.ts and 1 more), but has no `rust`.',
        'Derive the tables from one registry of these names, so that a new name cannot be missed in one of them.',
      ].join(' '),
    );
  });
});

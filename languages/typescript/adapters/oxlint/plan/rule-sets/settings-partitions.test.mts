import { describe, expect, it } from 'vitest';
import { settingsPartitions } from './settings-partitions.mts';

const SETTINGS = { react: { version: '18' }, nitpickerTestTimeoutPolicy: { limit: 5 } };

function member(files: readonly string[], rule: string, settings: unknown = SETTINGS) {
  return {
    group: { files, rules: {}, settings },
    override: { files, globals: {}, rules: { [rule]: 'error' } },
  };
}

function numbered(prefix: string, count: number): string[] {
  return Array.from({ length: count }, (_file, index) => `${prefix}${String(index)}.ts`);
}

function isBridged(rule: string): boolean {
  return rule.startsWith('js-');
}

describe('settingsPartitions', () => {
  it('gives the settings of our own plugins only to the run that loads plugins', () => {
    const partitions = settingsPartitions(
      [
        member(['a.ts'], 'eslint/no-debugger'),
        member(['b.ts'], 'js-nitpicker/no-comments'),
        member(['c.ts'], 'eslint/no-debugger', { react: { version: '18' } }),
      ],
      isBridged,
    );

    expect(partitions.map(({ settings, files }) => [settings, files])).toEqual([
      [{ react: { version: '18' } }, ['a.ts', 'c.ts']],
      [SETTINGS, ['b.ts']],
    ]);
  });

  it('runs each large group on its own and the small ones together', () => {
    const [large, larger] = [numbered('large', 1000), numbered('larger', 1200)];
    const partitions = settingsPartitions(
      [['a.ts'], large, larger, ['b.ts']].map((files) => member(files, 'eslint/no-debugger')),
      isBridged,
    );

    expect(partitions.map(({ files }) => files)).toEqual([['a.ts', 'b.ts'], large, larger]);
    expect(partitions.map(({ overrides }) => overrides.length)).toEqual([2, 1, 1]);
  });
});

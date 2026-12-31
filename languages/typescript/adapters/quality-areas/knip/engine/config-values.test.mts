import { describe, expect, it } from 'vitest';
import { configValue } from './config-values.mts';

describe('the parts of a config that the engine reads', () => {
  it('leave out other keys, functions and symbols, and hold no config twice inside itself', async () => {
    const test: Record<string, unknown> = {
      include: ['a.test.ts', undefined],
      hook: () => 'called',
      mark: Symbol('mark'),
    };
    test['again'] = { test };
    const alias = { '@': './src' };

    const value = await configValue({ test, resolve: { alias, same: alias }, plugins: ['x'] });

    expect(JSON.parse(JSON.stringify(value))).toEqual({
      test: { include: ['a.test.ts', null], again: { test: {} } },
      resolve: { alias, same: alias },
    });
  });

  it('are listed for every command and mode that a config function is asked for', async () => {
    const config = ({ command, mode }: { readonly command: string; readonly mode: string }) =>
      Promise.resolve({ root: `${command}-${mode}` });

    expect(await configValue([config, { root: 'plain' }])).toEqual([
      { root: 'serve-development' },
      { root: 'serve-production' },
      { root: 'build-development' },
      { root: 'build-production' },
      { root: 'plain' },
    ]);
  });
});

import { describe, expect, it } from 'vitest';
import { DATA_FLAG, generate, requireTypeStripping } from './run-mode.mjs';

const REFERENCE = { name: 'reference' };

type Finish = { readonly registry: ReadonlyMap<string, string>; readonly reference: unknown };

function recorded() {
  const calls: string[] = [];
  const finish = (name: string, code: number) => (done: Finish) => {
    calls.push(
      `${name} ${[...done.registry.keys()].join(',')} ${String(done.reference === REFERENCE)}`,
    );
    return code;
  };
  const steps = {
    registry() {
      calls.push('registry');
      return Promise.resolve([['eslint.json', 'eslint']]);
    },
    ruleMeta() {
      calls.push('rule meta');
      return Promise.resolve([['rule-meta.json', 'meta']]);
    },
    writeRegistry(registry: ReadonlyMap<string, string>) {
      calls.push(`write registry ${[...registry.keys()].join(',')}`);
    },
    reference() {
      calls.push('reference');
      return Promise.resolve(REFERENCE);
    },
    refresh(reference: unknown) {
      calls.push(`refresh ${String(reference === REFERENCE)}`);
      return Promise.resolve();
    },
    reportStale: finish('report stale', 1),
    writeData: finish('write data', 0),
    writeAll: finish('write all', 0),
  };
  return { calls, steps };
}

describe('the rule generator steps', () => {
  it('writes the registry, the rule data and every reference file with no flag', async () => {
    const { calls, steps } = recorded();

    expect([await generate([], steps), calls]).toEqual([
      0,
      [
        'registry',
        'rule meta',
        'write registry eslint.json,rule-meta.json',
        'reference',
        'refresh true',
        'write all eslint.json,rule-meta.json true',
      ],
    ]);
  });

  it('only compares with --check', async () => {
    const { calls, steps } = recorded();

    expect([await generate(['--check'], steps), calls]).toEqual([
      1,
      [
        'registry',
        'rule meta',
        'reference',
        'refresh true',
        'report stale eslint.json,rule-meta.json true',
      ],
    ]);
  });

  it('writes only the data files with --data, without the rule data', async () => {
    const { calls, steps } = recorded();

    expect([await generate([DATA_FLAG], steps), calls]).toEqual([
      0,
      ['registry', 'reference', 'refresh true', 'write data eslint.json true'],
    ]);
  });

  it('compares without the rule data with --check and --data', async () => {
    const { calls, steps } = recorded();

    expect([await generate(['--check', DATA_FLAG], steps), calls]).toEqual([
      1,
      ['registry', 'reference', 'refresh true', 'report stale eslint.json true'],
    ]);
  });
});

describe('requireTypeStripping', () => {
  it('lets a Node.js that strips types build the rule data', () => {
    expect(() => {
      requireTypeStripping(true);
    }).not.toThrow();
  });

  it('refuses a Node.js that cannot strip types', () => {
    expect(() => {
      requireTypeStripping(false);
    }).toThrow(
      'Building the lint policy rule data needs Node.js 22.18 or newer, which strips types',
    );
  });
});

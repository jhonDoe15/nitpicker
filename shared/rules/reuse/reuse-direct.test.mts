import { describe, expect, it } from 'vitest';
import type { FactImport } from '../facts/typed/fact-types.mts';
import type { ReuseDefinition } from '../facts/typed/reuse-module-types.mts';
import { duplicateDefinitionFindings } from './duplicate-definitions.mts';
import { exportedNameCollisionFindings } from './name-collisions.mts';
import { reuseFinding } from './reuse-finding.mts';

const CONTEXT = { analyzerName: 'reuse', isExcepted: () => false };

function definition(file: string, exported: boolean, key: string): ReuseDefinition {
  return {
    file,
    name: 'limit',
    kind: 'function',
    line: 1,
    exported,
    tokens: ['limit'],
    exportNames: exported ? ['limit'] : [],
    text: key,
    key,
    size: 1,
    lines: 1,
    literal: false,
    entry: false,
    used: true,
  };
}

function moduleOf(path: string, exported: boolean, key = 'same') {
  return { path, packageRoot: '', definitions: [definition(path, exported, key)] };
}

describe('the fix for a private copy of exported definitions', () => {
  it('names the exported copy that sorts first', () => {
    const exported = ['c.ts', 'b.ts', 'd.ts'].map((path) => moduleOf(path, true));
    const modules = [...exported, moduleOf('a.ts', false)];
    const finding = duplicateDefinitionFindings(modules, CONTEXT).find(
      ({ path }) => path === 'a.ts',
    );

    expect(finding?.message.split('. ')[1]).toBe('Import it from b.ts instead');
  });
});

describe('re-exports that lead back to their start', () => {
  const reexport = (from: string, to: string): FactImport => ({
    from,
    to,
    names: [{ name: '*' }],
    reexport: true,
  });

  it('find no origin and end', () => {
    const imports = [
      reexport('a.ts', 'b.ts'),
      reexport('b.ts', 'a.ts'),
      { from: 'main.ts', to: 'a.ts', names: [{ name: 'missing' }] },
    ];

    expect(exportedNameCollisionFindings([], imports, CONTEXT)).toEqual([]);
  });
});

describe('a finding of a key that is no rule', () => {
  it('is refused', () => {
    const details = { key: 'nowhere', path: 'a.ts', identity: 'x', values: {} };

    expect(() => reuseFinding('reuse', { ...details, symbol: undefined, line: undefined })).toThrow(
      '"nowhere" is not a reuse finding key',
    );
  });
});

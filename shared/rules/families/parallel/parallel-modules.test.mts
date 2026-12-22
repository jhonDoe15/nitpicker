import { describe, expect, it } from 'vitest';
import type { ReuseDefinition, ReuseModule } from '../../facts/typed/reuse-module-types.mts';
import {
  type Cluster,
  type Family,
  families,
  isBetter,
  parallelModuleFindings,
} from './parallel-modules.mts';

function definition(file: string, part: number, seed: number): ReuseDefinition {
  return {
    file,
    name: `part${String(part)}`,
    kind: 'function',
    line: part + 1,
    exported: true,
    exportNames: [`part${String(part)}`],
    text: '',
    key: '',
    size: 300,
    lines: 30,
    literal: false,
    entry: false,
    used: true,
    tokens: Array.from({ length: 300 }, (_, token) => `t${String((token * seed) % 97)}`),
  };
}

describe('parallelModuleFindings', () => {
  it('compares 60 modules of 10 same-named, different functions within a second or so', () => {
    const modules: ReuseModule[] = Array.from({ length: 60 }, (_, module) => {
      const file = `src/m${String(module)}/m.ts`;
      return {
        path: file,
        packageRoot: '',
        definitions: Array.from({ length: 10 }, (_, part) =>
          definition(file, part, (module + 1) * (part + 2)),
        ),
      };
    });
    const started = performance.now();

    expect(parallelModuleFindings(modules, () => [])).toEqual([]);
    expect(performance.now() - started).toBeLessThan(5000);
  });
});

function cluster(files: readonly string[]): Cluster {
  return { key: 'k', members: [], files: new Set(files) };
}

function family(files: readonly string[], shared: number): Family {
  return { files, shared: Array.from({ length: shared }, () => cluster(files)) };
}

describe('isBetter', () => {
  it.each([
    ['there is no family yet', family(['a', 'b'], 1), undefined, true],
    ['it has more files', family(['a', 'b', 'c'], 1), family(['a', 'b'], 5), true],
    [
      'it has as many files and more shared parts',
      family(['a', 'b'], 3),
      family(['a', 'c'], 2),
      true,
    ],
    [
      'it has as many files and as many shared parts',
      family(['a', 'b'], 2),
      family(['a', 'c'], 2),
      false,
    ],
    [
      'it has as many files and fewer shared parts',
      family(['a', 'b'], 1),
      family(['a', 'c'], 2),
      false,
    ],
    ['it has fewer files', family(['a'], 9), family(['a', 'b'], 1), false],
  ])('is %s: %s', (_, candidate, current, expected) => {
    expect(isBetter(candidate, current)).toBe(expected);
  });
});

describe('families', () => {
  it('forms no family from a cluster without files', () => {
    expect(families([cluster([])])).toEqual([]);
  });
});

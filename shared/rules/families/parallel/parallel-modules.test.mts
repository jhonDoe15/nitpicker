import { describe, expect, it } from 'vitest';
import type { ReuseDefinition, ReuseModule } from '../../facts/typed/reuse-module-types.mts';
import { parallelModuleFindings } from './parallel-modules.mts';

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

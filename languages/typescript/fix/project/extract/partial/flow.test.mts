import { describe, expect, it } from 'vitest';
import { typescriptApi } from '../../../../adapters/typed/typescript-program.mts';
import { memoryExtract } from '../../test-support/program-project.mts';
import type { RunSide } from '../typed/extract-types.mts';
import { writesOf } from '../writes.mts';
import { runAnalysis } from './flow.mts';
import { runRegion } from './runs.mts';

const ts = typescriptApi();

function analyzed(run: string, after = '') {
  const count = ts.createSourceFile('r.ts', run, ts.ScriptTarget.Latest).statements.length;
  const head = 'declare const use: any;\nexport async function a(p: any, items: any) {';
  const source = [head, run, after, '}', 'export function b() {}'].join('\n');
  const { env, units } = memoryExtract(source);
  const [unit] = units;
  const [first, ...rest] = unit.body?.statements.slice(0, count) ?? [];
  if (first === undefined) {
    throw new TypeError('The run is empty');
  }
  const statements = [first, ...rest] as const;
  const region = runRegion(statements, env.sourceFile);
  const writes = writesOf(unit, env.checker);
  const written = new Set(writes.map(({ symbol }) => symbol));
  const side: RunSide = {
    unit,
    statements,
    region,
    checker: env.checker,
    written,
    regionWrites: written,
  };
  return runAnalysis(side, written);
}

describe('runAnalysis', () => {
  it.each([
    ['a break inside a loop', 'for (;;) { if (p) break; }'],
    ['a continue inside a loop', 'while (p) { if (p) continue; }'],
    ['a break inside a switch', 'switch (p) { case 1: break; }'],
    ['a plain call', 'use(p);'],
  ])('allows %s', (_name, run) => {
    expect(analyzed(run)).toEqual({ output: { kind: 'none' } });
  });

  it.each([
    ['breaks out', 'if (p) break;', 'the run jumps out of itself'],
    [
      'continues out of a switch',
      'switch (p) { case 1: continue; }',
      'the run jumps out of itself',
    ],
    ['jumps to a label', 'for (;;) { break out; }', 'the run jumps out of itself'],
    ['returns early', 'if (p) return p;', 'the run returns early on some paths'],
    ['awaits', 'await p;', 'the run awaits or yields'],
    ['loops with await', 'for await (const x of items) { use(x); }', 'the run awaits or yields'],
    ['declares a var', 'var x = p;', 'the run declares a var'],
  ])('declines a run that %s', (_name, run, problem) => {
    expect(analyzed(run)).toEqual({ problem });
  });

  it('allows a closure over destructured constants', () => {
    expect(analyzed('const { x: [y] } = p;\nuse(() => y);')).toEqual({
      output: { kind: 'none' },
    });
  });

  it('declines a closure over a destructured variable', () => {
    expect(analyzed('let [y] = p;\nuse(() => y);')).toEqual({
      problem: 'a closure in the run uses a variable that the run declares',
    });
  });

  it('hands a constant used later back with its type', () => {
    expect(analyzed('const total: number = p;', 'use(total);')).toEqual({
      output: { kind: 'value', where: '0:0', name: 'total', keyword: 'const', typeText: 'number' },
    });
  });

  it('hands a variable used later back as a variable', () => {
    expect(analyzed('let total = p;', 'use(total);')).toEqual({
      output: { kind: 'value', where: '0:0', name: 'total', keyword: 'let', typeText: undefined },
    });
  });

  it('declines a run that both returns and defines a value used later', () => {
    expect(analyzed('const x = p;\nreturn p;', 'use(x);')).toEqual({
      problem: 'the run returns a value and also defines one that the code after it uses',
    });
  });
});

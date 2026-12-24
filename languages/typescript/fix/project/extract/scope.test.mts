import { describe, expect, it } from 'vitest';
import { memoryExtract } from '../test-support/program-project.mts';
import { declarationsOf, templateProblem } from './scope.mts';

const ENCLOSING = 'the code reads arguments or a variable of an enclosing scope';

function problemIn(prelude: string, body: string): string | undefined {
  const { env, units } = memoryExtract(
    `${prelude}\nexport function a() {\n  ${body}\n}\nexport function b() {}\n`,
  );
  return templateProblem([units[0]], { ...env, unit: units[0], holeNodes: [] });
}

describe('declarationsOf', () => {
  it('has none without a symbol', () => {
    expect(declarationsOf(undefined)).toEqual([]);
  });

  it('has none for a symbol the compiler made up', () => {
    const { env, units } = memoryExtract(
      'export function a() { return undefined; }\nexport function b() {}\n',
    );
    const found = env.checker.getSymbolsInScope(units[0], 4);
    const builtIn = found.find((symbol) => symbol.name === 'undefined');
    expect([builtIn?.name, declarationsOf(builtIn)]).toEqual(['undefined', []]);
  });
});

describe('templateProblem', () => {
  it.each([
    ['an import', "import { one } from './one';", 'return one;'],
    ['a default import', "import one from './one';", 'return one;'],
    ['a module constant', 'const one = 1;', 'return one;'],
    ['a destructured module constant', 'const { x: { one } } = { x: { one: 1 } };', 'return one;'],
    ['an array pattern', 'const [one] = [1];', 'return one;'],
    ['a module function', 'function one() {}', 'return one;'],
    ['a module class', 'class One {}', 'return One;'],
    ['a module enum', 'enum One { A }', 'return One.A;'],
    ['a local', '', 'const one = 1; return one;'],
  ])('lets the code read %s', (_name, prelude, body) => {
    expect(problemIn(prelude, body)).toBeUndefined();
  });

  it.each([
    ['a variable of a module block', 'if (true) { var one = 1; }', 'return one;'],
    ['a catch binding', 'try {} catch (one) { var copy = one; }', 'return copy;'],
    ['arguments', '', 'return arguments;'],
  ])('declines %s', (_name, prelude, body) => {
    expect(problemIn(prelude, body)).toBe(ENCLOSING);
  });
});

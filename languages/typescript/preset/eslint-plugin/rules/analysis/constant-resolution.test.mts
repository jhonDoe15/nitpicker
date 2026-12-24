import { AST_NODE_TYPES } from '@typescript-eslint/utils';
import { describe, expect, it } from 'vitest';
import { probed } from '../../test-support/probes/probe.mts';
import { constantNumber, resolveFunction, stringValue } from './constant-resolution.mts';
import { staticKeyName } from './static-shapes.mts';
import { moduleVariableKind } from './test-code-analysis.mts';

const USED = 'CallExpression[callee.name="use"] > :first-child';

function numberOf(declarations: string, expression: string) {
  const [value] = probed(`${declarations}\nuse(${expression});`, USED, (node, probe) =>
    constantNumber(probe, node),
  );
  return value;
}

function chain(length: number) {
  const links = Array.from(
    { length },
    (_value, index) => `const x${String(index + 1)} = x${String(index)} + 1;`,
  );
  return ['const x0 = 1;', ...links].join('\n');
}

describe('constant resolution', () => {
  it('folds signed and nested arithmetic over constants', () => {
    const declarations = 'const two = -2; const base = two * (3 + 1) as number;';

    expect(
      ['two', 'base', '+two', 'base / two', '-two - 1'].map((each) => numberOf(declarations, each)),
    ).toEqual([-2, -8, -2, 4, 1]);
  });

  it('gives no number for what it cannot fold', () => {
    const declarations = 'let changing = 1; const text = "1";';

    expect(
      ['changing', 'text', '-text', '2 + changing', '2 ** 3', '~2', 'missing'].map((each) =>
        numberOf(declarations, each),
      ),
    ).toEqual([undefined, undefined, undefined, undefined, undefined, undefined, undefined]);
  });

  it('stops following a chain of constants that is too long', () => {
    expect([numberOf(chain(3), 'x3'), numberOf(chain(12), 'x12')]).toEqual([4, undefined]);
  });

  it('reads the text of a literal or a template without parts', () => {
    const texts = probed(
      'use("a", `b`, `c${d}`, 1, tag`\\unicode`);',
      'TemplateLiteral, Literal',
      stringValue,
    );

    expect(texts).toEqual(['a', 'b', undefined, undefined, undefined]);
  });

  it('resolves a call to a function declared once or held in a constant', () => {
    const code = [
      'function declared() {}',
      'const arrow = () => {};',
      'let changing = () => {};',
      'const value = 1;',
      'declared(); arrow(); changing(); value(); unknown(); this.method();',
    ].join('\n');

    expect(
      probed(code, 'CallExpression > .callee', (node, probe) => resolveFunction(probe, node)?.type),
    ).toEqual([
      'FunctionDeclaration',
      'ArrowFunctionExpression',
      undefined,
      undefined,
      undefined,
      undefined,
    ]);
  });
});

describe('module variables and static keys', () => {
  it('names the declaration kind only of a module variable declared once', () => {
    const code = [
      'let counter = 0;',
      'var again = 1; var again = 2;',
      'function f() { let local = 1; use(local); }',
      'use(counter, again, missing);',
    ].join('\n');

    expect(
      probed(code, 'CallExpression > Identifier.arguments', (node, probe) =>
        node.type === AST_NODE_TYPES.Identifier ? moduleVariableKind(probe, node) : undefined,
      ),
    ).toEqual([undefined, 'let', undefined, undefined]);
  });

  it('names a property only when its key is fixed text', () => {
    const code = 'const shape = { plain: 1, "quoted": 2, 3: 4, [computed]: 5 };';

    expect(
      probed(code, 'Property', (node) =>
        node.type === AST_NODE_TYPES.Property ? staticKeyName(node) : '',
      ),
    ).toEqual(['plain', 'quoted', undefined, undefined]);
  });
});

import { AST_NODE_TYPES } from '@typescript-eslint/utils';
import { describe, expect, it } from 'vitest';
import { isInvariant, plainChainRoot } from '../invariants.mts';
import { argumentOf, probed } from '../../../support/test-support/probe.mts';

function invariant(body: string, extra: string): boolean | undefined {
  const code = `for (const id of ids) { ${body} load(${extra}); }`;
  const [found] = probed(code, 'CallExpression[callee.name="load"]', (node, context) => {
    const loop = context.sourceCode
      .getAncestors(node)
      .find((each) => each.type === AST_NODE_TYPES.ForOfStatement);
    return loop?.type === AST_NODE_TYPES.ForOfStatement
      ? isInvariant(context.sourceCode, argumentOf(node, 0), {
          range: loop.range,
          body: loop.body,
          target: node,
        })
      : undefined;
  });
  return found;
}

describe('isInvariant', () => {
  it.each([
    ['', 'scope'],
    ['', 'this.scope'],
    ['', 'a!.b'],
    ['run(); this.log.info(1);', 'this.scope'],
    ['other.count = 1; other.reload();', 'scope'],
    ['this.count = 1;', 'scope'],
    ['names["x"].push(1);', 'scope'],
    ['(a ?? b).c++; delete d[0].e; -f.g;', 'scope'],
  ])('holds after %j for %s', (body, extra) => {
    expect(invariant(body, extra)).toStrictEqual(true);
  });

  it.each([
    ['this.items.push(1);', 'this.scope'],
    ['this.count++;', 'this.scope'],
    ['delete this.cache.key;', 'this.scope'],
    ['scope.items.push(1);', 'scope.name'],
    ['scope?.items.push(1);', 'scope.name'],
    ['(scope!.list as string[]).push(1);', 'scope.name'],
    ['scope.build().add(1);', 'scope.name'],
    ['scope.count++;', 'scope.count'],
    ['delete scope.name;', 'scope'],
    ['', 'delete scope.name'],
    ['', '{ get a() { return 1; } }'],
  ])('breaks after %j for %s', (body, extra) => {
    expect(invariant(body, extra)).toStrictEqual(false);
  });
});

describe('plainChainRoot', () => {
  it.each([
    ['a.b.c;', 'a'],
    ['a?.b;', undefined],
    ['a["b"];', undefined],
    ['a;', 'a'],
  ])('finds the root of %s', (code, root) => {
    expect(
      probed(code, 'ExpressionStatement', (node, context) => {
        const chain =
          node.type === AST_NODE_TYPES.ExpressionStatement &&
          node.expression.type === AST_NODE_TYPES.ChainExpression
            ? node.expression.expression
            : node.type === AST_NODE_TYPES.ExpressionStatement && node.expression;
        const found = chain === false ? undefined : plainChainRoot(chain);
        return found === undefined ? undefined : context.sourceCode.getText(found);
      }),
    ).toStrictEqual([root]);
  });
});

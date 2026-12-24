import { AST_NODE_TYPES } from '@typescript-eslint/utils';
import { describe, expect, it } from 'vitest';
import { probed } from '../../test-support/probe-calls.mts';
import { isStableReceiver } from '../facts/stable-receiver.mts';

function isStable(statement: string): boolean | undefined {
  const code = `const ids = [1];\n${statement}\nids.map(run);`;
  return probed({ code, selector: 'CallExpression:exit' }, (context, node) =>
    node.type === AST_NODE_TYPES.CallExpression &&
    node.callee.type === AST_NODE_TYPES.MemberExpression &&
    node.callee.property.type === AST_NODE_TYPES.Identifier &&
    node.callee.property.name === 'map'
      ? isStableReceiver(context, {
          receiver: node.callee.object,
          callback: node.arguments[0] ?? node,
        })
      : undefined,
  ).findLast((result) => result !== undefined);
}

describe('a constant that is mapped', () => {
  it.each(['ids[key]();', "ids['push'](2);"])('may change through %s', (statement) => {
    expect(isStable(statement)).toBe(false);
  });

  it.each(["ids['at'](0);", 'class A { #n; f() { return ids.#n(); } }'])(
    'is not changed by %s',
    (statement) => {
      expect(isStable(statement)).toBe(true);
    },
  );
});

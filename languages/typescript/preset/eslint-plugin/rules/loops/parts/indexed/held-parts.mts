import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { Context } from '../../../security/security-values.mts';
import { identifierName } from '../../../typed/node-views.mts';
import { calleeName, isFunction, literalValue } from '../../../typed/syntax-views.mts';
import { descendants, type EnclosingLoop, type LoopNode } from '../../shapes/loop-shapes.mts';
import { holdsParts } from '../part-lists.mts';
import { isText } from '../part-values.mts';

const TAKERS = new Set(['shift', 'pop']);

type Held = {
  readonly list: TSESTree.Expression;
  readonly keys: Context['sourceCode']['visitorKeys'];
};

function readsLength(value: TSESTree.Node, { list, keys }: Held): boolean {
  const name = calleeName(list);
  return descendants(value, keys, isFunction).some(
    (node) =>
      node.type === AST_NODE_TYPES.MemberExpression &&
      calleeName(node) === 'length' &&
      name !== '' &&
      calleeName(node.object) === name,
  );
}

function startsAtZero(init: TSESTree.ForStatement['init'], index: string): boolean {
  return (
    init?.type === AST_NODE_TYPES.VariableDeclaration &&
    init.declarations.some(
      ({ id, init: start }) =>
        identifierName(id) === index && start?.type === AST_NODE_TYPES.Literal && start.value === 0,
    )
  );
}

function raisesByOne(update: TSESTree.ForStatement['update'], index: string): boolean {
  if (update?.type === AST_NODE_TYPES.UpdateExpression) {
    return update.operator === '++' && identifierName(update.argument) === index;
  }
  return (
    update?.type === AST_NODE_TYPES.AssignmentExpression &&
    update.operator === '+=' &&
    literalValue(update.right) === 1 &&
    identifierName(update.left) === index
  );
}

function testsBelowLength(test: TSESTree.ForStatement['test'], index: string, held: Held): boolean {
  return (
    test?.type === AST_NODE_TYPES.BinaryExpression &&
    test.operator === '<' &&
    identifierName(test.left) === index &&
    readsLength(test.right, held)
  );
}

function indexedList(
  node: TSESTree.MemberExpression,
  loop: LoopNode,
  keys: Held['keys'],
): TSESTree.Expression | undefined {
  const index = node.computed ? identifierName(node.property) : undefined;
  const counted =
    index !== undefined &&
    loop.type === AST_NODE_TYPES.ForStatement &&
    startsAtZero(loop.init, index) &&
    raisesByOne(loop.update, index) &&
    testsBelowLength(loop.test, index, { list: node.object, keys });
  return counted ? node.object : undefined;
}

function takenList(
  node: TSESTree.Node,
  loop: LoopNode,
  keys: Held['keys'],
): TSESTree.Expression | undefined {
  const callee = node.type === AST_NODE_TYPES.CallExpression ? node.callee : undefined;
  if (callee?.type !== AST_NODE_TYPES.MemberExpression || !TAKERS.has(calleeName(callee))) {
    return undefined;
  }
  const test = 'test' in loop ? loop.test : undefined;
  return test && readsLength(test, { list: callee.object, keys }) ? callee.object : undefined;
}

function pickedList(
  node: TSESTree.Node,
  { loop }: EnclosingLoop,
  keys: Held['keys'],
): TSESTree.Expression | undefined {
  if (loop === undefined) {
    return undefined;
  }
  return node.type === AST_NODE_TYPES.MemberExpression
    ? indexedList(node, loop, keys)
    : takenList(node, loop, keys);
}

export function isHeldPart(node: TSESTree.Node, found: EnclosingLoop, context: Context): boolean {
  const list = pickedList(node, found, context.sourceCode.visitorKeys);
  return list !== undefined && holdsParts(list, context) && !isText(context, node);
}

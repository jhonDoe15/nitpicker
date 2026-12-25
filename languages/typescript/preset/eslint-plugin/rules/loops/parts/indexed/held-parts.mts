import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { Context } from '../../../security/security-values.mts';
import { identifierName } from '../../../typed/node-views.mts';
import { calleeName, isFunction, literalValue } from '../../../typed/syntax-views.mts';
import { descendants, type EnclosingLoop } from '../../shapes/loop-shapes.mts';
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

function countsOver(index: string, loop: TSESTree.ForStatement, held: Held): boolean {
  const { init, test, update } = loop;
  const declared =
    init?.type === AST_NODE_TYPES.VariableDeclaration &&
    init.declarations.some(
      (each) => identifierName(each.id) === index && literalValue(each.init ?? each.id) === 0,
    );
  const raised =
    (update?.type === AST_NODE_TYPES.UpdateExpression &&
      update.operator === '++' &&
      identifierName(update.argument) === index) ||
    (update?.type === AST_NODE_TYPES.AssignmentExpression &&
      update.operator === '+=' &&
      literalValue(update.right) === 1 &&
      identifierName(update.left) === index);
  return (
    declared &&
    raised &&
    test?.type === AST_NODE_TYPES.BinaryExpression &&
    test.operator === '<' &&
    identifierName(test.left) === index &&
    readsLength(test.right, held)
  );
}

function pickedList(
  node: TSESTree.Node,
  { loop }: EnclosingLoop,
  keys: Held['keys'],
): TSESTree.Expression | undefined {
  if (loop === undefined) {
    return undefined;
  }
  if (node.type === AST_NODE_TYPES.MemberExpression) {
    const index = node.computed ? identifierName(node.property) : undefined;
    const counted =
      index !== undefined &&
      loop.type === AST_NODE_TYPES.ForStatement &&
      countsOver(index, loop, { list: node.object, keys });
    return counted ? node.object : undefined;
  }
  const callee = node.type === AST_NODE_TYPES.CallExpression ? node.callee : undefined;
  if (callee?.type !== AST_NODE_TYPES.MemberExpression || !TAKERS.has(calleeName(callee))) {
    return undefined;
  }
  const test = 'test' in loop ? (loop.test ?? undefined) : undefined;
  return test !== undefined && readsLength(test, { list: callee.object, keys })
    ? callee.object
    : undefined;
}

export function isHeldPart(node: TSESTree.Node, found: EnclosingLoop, context: Context): boolean {
  if (found.callback !== undefined) {
    return false;
  }
  const list = pickedList(node, found, context.sourceCode.visitorKeys);
  return list !== undefined && holdsParts(list, context) && !isText(context, node);
}

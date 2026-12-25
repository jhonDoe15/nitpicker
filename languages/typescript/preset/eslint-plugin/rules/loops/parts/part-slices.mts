import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { Context } from '../../security/security-values.mts';
import { hasArrayType } from '../../support/checked-types.mts';
import { identifierName } from '../../typed/node-views.mts';
import { calleeName, literalValue } from '../../typed/syntax-views.mts';
import { namesIn, referencedNames } from '../repeats/loop-names.mts';
import type { EnclosingLoop } from '../shapes/loop-shapes.mts';
import { changingNames, ownNames, passNodes } from '../bounded/pass-changes.mts';
import { isRange, measuresItem } from './slice-bounds.mts';

type Slice = TSESTree.CallExpression & { readonly callee: TSESTree.MemberExpression };

const SPLICE = 'splice';
const SLICES = new Set(['slice', SPLICE, 'subarray']);

function isSlice(node: TSESTree.Node): node is Slice {
  return (
    node.type === AST_NODE_TYPES.CallExpression &&
    node.callee.type === AST_NODE_TYPES.MemberExpression &&
    SLICES.has(calleeName(node.callee))
  );
}

function endsOneAfter(start: TSESTree.Node, end: TSESTree.Node): boolean {
  if (end.type === AST_NODE_TYPES.BinaryExpression) {
    const name = identifierName(start);
    return (
      end.operator === '+' &&
      literalValue(end.right) === 1 &&
      name !== undefined &&
      identifierName(end.left) === name
    );
  }
  return literalValue(start) === 0 && literalValue(end) === 1;
}

function takesOneItem({ callee, arguments: [start, end] }: Slice): boolean {
  if (start === undefined || end === undefined) {
    return false;
  }
  return calleeName(callee) === SPLICE ? literalValue(end) === 1 : endsOneAfter(start, end);
}

function isCutDown(source: TSESTree.Node, found: EnclosingLoop, context: Context): boolean {
  const { visitorKeys } = context.sourceCode;
  const name = calleeName(source);
  return (
    name !== '' &&
    passNodes(found, visitorKeys).some((node) => {
      if (node.type === AST_NODE_TYPES.AssignmentExpression) {
        return calleeName(node.left) === name && referencedNames(node.right, visitorKeys).has(name);
      }
      return (
        isSlice(node) &&
        calleeName(node.callee) === SPLICE &&
        calleeName(node.callee.object) === name
      );
    })
  );
}

function walksOver(source: TSESTree.Node, { callback, loop }: EnclosingLoop): boolean {
  if (callback !== undefined || loop.type !== AST_NODE_TYPES.ForOfStatement) {
    return false;
  }
  const name = calleeName(source);
  return name !== '' && calleeName(loop.right) === name;
}

function movesAlong(slice: Slice, found: EnclosingLoop, context: Context): boolean {
  const { visitorKeys } = context.sourceCode;
  const source = slice.callee.object;
  const sourceNames = referencedNames(source, visitorKeys);
  const changing = changingNames(found, context);
  const walked = walksOver(source, found);
  const range = isRange(slice.arguments, found, context);
  const moves = slice.arguments.some(
    (bound, position) =>
      [...referencedNames(bound, visitorKeys)].some(
        (name) => !sourceNames.has(name) && ((position === 0 && walked) || changing.has(name)),
      ) &&
      (range || !measuresItem(bound, source, { found, context })),
  );
  if (!moves) {
    return false;
  }
  const own = ownNames(found, visitorKeys);
  const ofTheItem = [...namesIn(source, visitorKeys)].some((name) => own.has(name));
  return !ofTheItem || hasArrayType(context, source, false) === 'yes';
}

export function isPartSlice(node: TSESTree.Node, found: EnclosingLoop, context: Context): boolean {
  if (!isSlice(node) || takesOneItem(node)) {
    return false;
  }
  return (
    calleeName(node.callee) === SPLICE ||
    isCutDown(node.callee.object, found, context) ||
    movesAlong(node, found, context)
  );
}

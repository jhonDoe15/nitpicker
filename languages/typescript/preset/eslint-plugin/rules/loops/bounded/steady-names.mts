import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { Context } from '../../security/security-values.mts';
import { calleeName, TYPE_WRAPPERS, unwrapOf } from '../../typed/syntax-views.mts';
import { innerCalls } from '../builders/chain-execution.mts';
import { isReference } from '../paging-calls.mts';
import { isConsumingCall, itemNames } from '../repeats/loop-names.mts';
import { intoFunctions, outerNames } from '../repeats/polling-loops.mts';
import { descendants, type LoopNode, type VisitorKeys } from '../shapes/loop-shapes.mts';
import { passNodes, targetNames, writtenNames } from './pass-changes.mts';

type Write = { readonly names: readonly string[]; readonly value: TSESTree.Node | undefined };

const CLOCKS = new Set(['Date.now', 'performance.now']);

function isClock(node: TSESTree.Node): boolean {
  if (node.type === AST_NODE_TYPES.NewExpression) {
    return calleeName(node.callee) === 'Date';
  }
  const callee = node.type === AST_NODE_TYPES.CallExpression ? node.callee : undefined;
  return (
    callee?.type === AST_NODE_TYPES.MemberExpression &&
    CLOCKS.has(`${calleeName(callee.object)}.${calleeName(callee)}`)
  );
}

function awaitedCalls(value: TSESTree.Node): ReadonlySet<TSESTree.Node> {
  const plain = unwrapOf(value, TYPE_WRAPPERS);
  const awaited =
    plain.type === AST_NODE_TYPES.AwaitExpression
      ? unwrapOf(plain.argument, TYPE_WRAPPERS)
      : undefined;
  if (awaited?.type === AST_NODE_TYPES.TaggedTemplateExpression) {
    return new Set([awaited]);
  }
  if (awaited?.type !== AST_NODE_TYPES.CallExpression) {
    return new Set();
  }
  return new Set([awaited, ...innerCalls(awaited).filter((call) => !isConsumingCall(call))]);
}

function isWork(node: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.CallExpression ||
    node.type === AST_NODE_TYPES.NewExpression ||
    node.type === AST_NODE_TYPES.TaggedTemplateExpression ||
    node.type === AST_NODE_TYPES.UpdateExpression ||
    node.type === AST_NODE_TYPES.AssignmentExpression ||
    node.type === AST_NODE_TYPES.YieldExpression
  );
}

export function readName(node: TSESTree.Node): string {
  if (node.type === AST_NODE_TYPES.Identifier) {
    return isReference(node) ? node.name : '';
  }
  const { parent } = node;
  const called = parent?.type === AST_NODE_TYPES.CallExpression && parent.callee === node;
  return called ? '' : calleeName(node);
}

function isSteady(
  { value }: Write,
  changing: ReadonlySet<string>,
  visitorKeys: VisitorKeys,
): boolean {
  if (value === undefined) {
    return false;
  }
  const awaited = awaitedCalls(value);
  return descendants(value, visitorKeys, intoFunctions).every(
    (node) =>
      !changing.has(readName(node)) && (!isWork(node) || awaited.has(node) || isClock(node)),
  );
}

function writeOf(node: TSESTree.Node): Write {
  if (node.type === AST_NODE_TYPES.VariableDeclarator) {
    return node.init === null
      ? { names: [], value: undefined }
      : { names: targetNames(node.id), value: node.init };
  }
  const value =
    node.type === AST_NODE_TYPES.AssignmentExpression && node.operator === '='
      ? node.right
      : undefined;
  return { names: writtenNames(node), value };
}

export function unsteadyNames(loop: LoopNode, context: Context): ReadonlySet<string> {
  const { visitorKeys } = context.sourceCode;
  const found = { loop, child: loop.body };
  const always = [...itemNames(found, visitorKeys), ...outerNames(loop, context)];
  const writes = passNodes(found, visitorKeys)
    .map(writeOf)
    .filter(({ names }) => names.length > 0);
  return writes.reduce<ReadonlySet<string>>(
    (changing) =>
      new Set([
        ...always,
        ...writes
          .filter((write) => !isSteady(write, changing, visitorKeys))
          .flatMap(({ names }) => names),
      ]),
    new Set([...always, ...writes.flatMap(({ names }) => names)]),
  );
}

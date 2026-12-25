import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { Context } from '../../security/security-values.mts';
import { calleeName, TYPE_WRAPPERS, unwrapOf } from '../../typed/syntax-views.mts';
import { innerCalls } from '../builders/chain-execution.mts';
import { isConsumingCall, isReference, itemNames } from '../repeats/loop-names.mts';
import { intoFunctions, outerNames } from '../repeats/polling-loops.mts';
import { descendants, type LoopNode, type VisitorKeys } from '../shapes/loop-shapes.mts';
import { passNodes, targetNames, writtenTarget } from './pass-changes.mts';

type Write = { readonly target: TSESTree.Node; readonly value: TSESTree.Node | undefined };
type Changing = { readonly names: ReadonlySet<string>; readonly properties: ReadonlySet<string> };

const CLOCKS = new Set(['Date.now', 'performance.now']);
const CONVERSIONS = new Set(['String', 'Number', 'BigInt', 'parseInt', 'parseFloat']);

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

function isConversion(node: TSESTree.Node): boolean {
  if (node.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const { callee } = node;
  if (callee.type === AST_NODE_TYPES.Identifier) {
    return CONVERSIONS.has(callee.name);
  }
  return (
    callee.type === AST_NODE_TYPES.MemberExpression &&
    callee.object.type === AST_NODE_TYPES.MemberExpression &&
    calleeName(callee) === 'toString' &&
    node.arguments.length === 0
  );
}

function isWork(node: TSESTree.Node): boolean {
  if (isConversion(node)) {
    return false;
  }
  return (
    node.type === AST_NODE_TYPES.CallExpression ||
    node.type === AST_NODE_TYPES.NewExpression ||
    node.type === AST_NODE_TYPES.TaggedTemplateExpression ||
    node.type === AST_NODE_TYPES.UpdateExpression ||
    node.type === AST_NODE_TYPES.AssignmentExpression ||
    node.type === AST_NODE_TYPES.YieldExpression
  );
}

export function readsChanging(node: TSESTree.Node, { names, properties }: Changing): boolean {
  if (node.type === AST_NODE_TYPES.Identifier) {
    return isReference(node) && names.has(node.name);
  }
  const { parent } = node;
  const called = parent?.type === AST_NODE_TYPES.CallExpression && parent.callee === node;
  const name = calleeName(node);
  return !called && properties.has(name) && names.has(name);
}

function isSteady({ value }: Write, changing: Changing, visitorKeys: VisitorKeys): boolean {
  if (value === undefined) {
    return false;
  }
  const awaited = awaitedCalls(value);
  return descendants(value, visitorKeys, intoFunctions).every(
    (node) =>
      !readsChanging(node, changing) && (!isWork(node) || awaited.has(node) || isClock(node)),
  );
}

function writeOf(node: TSESTree.Node): Write | undefined {
  if (node.type === AST_NODE_TYPES.VariableDeclarator) {
    return node.init === null ? undefined : { target: node.id, value: node.init };
  }
  const target = writtenTarget(node);
  const value =
    node.type === AST_NODE_TYPES.AssignmentExpression && node.operator === '='
      ? node.right
      : undefined;
  return target === undefined ? undefined : { target, value };
}

function namesOf(writes: readonly Write[]): string[] {
  return writes.flatMap(({ target }) => targetNames(target));
}

export function unsteadyNames(loop: LoopNode, context: Context): Changing {
  const { visitorKeys } = context.sourceCode;
  const found = { loop, child: loop.body };
  const always = [...itemNames(found, visitorKeys), ...outerNames(loop, context)];
  const writes = passNodes(found, visitorKeys)
    .map(writeOf)
    .filter((write) => write !== undefined);
  const properties = new Set(
    namesOf(writes.filter(({ target }) => target.type === AST_NODE_TYPES.MemberExpression)),
  );
  const names = writes.reduce<ReadonlySet<string>>(
    (changing) =>
      new Set([
        ...always,
        ...namesOf(
          writes.filter((write) => !isSteady(write, { names: changing, properties }, visitorKeys)),
        ),
      ]),
    new Set([...always, ...namesOf(writes)]),
  );
  return { names, properties };
}

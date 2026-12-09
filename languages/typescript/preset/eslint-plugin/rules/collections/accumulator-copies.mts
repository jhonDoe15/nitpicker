import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { nameOf } from '../typed/node-views.mts';

type FunctionNode = TSESTree.ArrowFunctionExpression | TSESTree.FunctionExpression;

const COPYING_METHODS = new Set(['slice', 'toSpliced', 'toSorted', 'toReversed', 'with']);

export type AccumulatorCopy = {
  readonly receiver: TSESTree.Identifier;
  readonly needsArray: boolean;
  readonly copy: string;
};

function constDeclarators(statement: TSESTree.Statement): readonly TSESTree.VariableDeclarator[] {
  return statement.type === AST_NODE_TYPES.VariableDeclaration && statement.kind === 'const'
    ? statement.declarations
    : [];
}

function aliasesOf(reducer: FunctionNode, accumulator: string): ReadonlySet<string> {
  const names = new Set([accumulator]);
  const body = reducer.body.type === AST_NODE_TYPES.BlockStatement ? reducer.body.body : [];
  for (const { id, init } of body.flatMap(constDeclarators)) {
    if (
      id.type === AST_NODE_TYPES.Identifier &&
      init?.type === AST_NODE_TYPES.Identifier &&
      names.has(init.name)
    ) {
      names.add(id.name);
    }
  }
  return names;
}

function heldIdentifier(
  node: TSESTree.Node | undefined,
  names: ReadonlySet<string>,
): TSESTree.Identifier | undefined {
  return node?.type === AST_NODE_TYPES.Identifier && names.has(node.name) ? node : undefined;
}

function staticCall(
  call: TSESTree.CallExpression,
): { readonly owner: string; readonly method: string } | undefined {
  const { callee } = call;
  if (callee.type !== AST_NODE_TYPES.MemberExpression || callee.computed) {
    return undefined;
  }
  const owner = callee.object.type === AST_NODE_TYPES.Identifier ? callee.object.name : undefined;
  const method = nameOf(callee.property);
  return owner === undefined || method === undefined ? undefined : { owner, method };
}

function assignCopy(
  call: TSESTree.CallExpression,
  names: ReadonlySet<string>,
): AccumulatorCopy | undefined {
  const [target, ...sources] = call.arguments;
  const fresh = target?.type === AST_NODE_TYPES.ObjectExpression;
  const receiver = fresh
    ? sources.map((source) => heldIdentifier(source, names)).find((found) => found !== undefined)
    : undefined;
  return receiver && { receiver, needsArray: false, copy: 'Object.assign({}, ...)' };
}

function arrayFromCopy(
  call: TSESTree.CallExpression,
  found: ReturnType<typeof staticCall>,
  names: ReadonlySet<string>,
): AccumulatorCopy | undefined {
  const receiver =
    found?.owner === 'Array' && found.method === 'from' && call.arguments.length === 1
      ? heldIdentifier(call.arguments[0], names)
      : undefined;
  return receiver && { receiver, needsArray: true, copy: 'Array.from' };
}

function staticCopy(
  call: TSESTree.CallExpression,
  names: ReadonlySet<string>,
): AccumulatorCopy | undefined {
  const found = staticCall(call);
  if (found?.owner === 'Object' && found.method === 'assign') {
    return assignCopy(call, names);
  }
  return arrayFromCopy(call, found, names);
}

function methodCopy(
  call: TSESTree.CallExpression,
  names: ReadonlySet<string>,
): AccumulatorCopy | undefined {
  const { callee } = call;
  const method =
    callee.type === AST_NODE_TYPES.MemberExpression && !callee.computed
      ? nameOf(callee.property)
      : undefined;
  const receiver =
    method !== undefined &&
    COPYING_METHODS.has(method) &&
    callee.type === AST_NODE_TYPES.MemberExpression
      ? heldIdentifier(callee.object, names)
      : undefined;
  return receiver && method !== undefined
    ? { receiver, needsArray: true, copy: method }
    : undefined;
}

export function accumulatorCopy(
  call: TSESTree.CallExpression,
  reducer: FunctionNode,
): AccumulatorCopy | undefined {
  const first = reducer.params[0];
  if (first?.type !== AST_NODE_TYPES.Identifier) {
    return undefined;
  }
  const names = aliasesOf(reducer, first.name);
  return staticCopy(call, names) ?? methodCopy(call, names);
}

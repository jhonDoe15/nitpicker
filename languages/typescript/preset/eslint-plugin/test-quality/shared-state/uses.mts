import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { memberName } from '../../rules/analysis/test-code-analysis.mts';
import { isNode, nameOf } from '../../rules/typed/node-views.mts';
import { chainOf, depthFirst, objectChildren } from '../../../../../../shared/traversal.mts';
import { lastOf } from '../../../../../../shared/lists/lists.mts';
import { enclosingFunction } from '../test-calls.mts';

export type Kind = 'Array' | 'Map' | 'Set' | 'Object';

const DELETE = 'delete';
const CLEAR = 'clear';
const SPLICE = 'splice';
const ARRAY_MUTATORS = [
  'push',
  'pop',
  'shift',
  'unshift',
  SPLICE,
  'sort',
  'reverse',
  'fill',
  'copyWithin',
];
const MAP_MUTATORS = ['set', DELETE, CLEAR];
const SET_MUTATORS = ['add', DELETE, CLEAR];
export type Use = {
  readonly path: TSESTree.Node;
  readonly members: number;
  readonly method: string | undefined;
  readonly passed: readonly TSESTree.Node[];
};

function calledAt(path: TSESTree.Node): TSESTree.CallExpression | undefined {
  const { parent } = path;
  return parent?.type === AST_NODE_TYPES.CallExpression && parent.callee === path
    ? parent
    : undefined;
}

export function useOf(reference: TSESTree.Node): Use {
  const paths = chainOf<TSESTree.Node>(reference, (node) =>
    node.parent?.type === AST_NODE_TYPES.MemberExpression && node.parent.object === node
      ? node.parent
      : undefined,
  );
  const path = lastOf(paths, reference);
  const members = paths.length - 1;
  const call = calledAt(path);
  const method =
    call !== undefined && path.type === AST_NODE_TYPES.MemberExpression
      ? nameOf(path.property)
      : undefined;
  return { path, members, method, passed: call?.arguments ?? [] };
}

function writesMember({ path, members }: Use): boolean {
  const { parent } = path;
  if (parent === undefined || members === 0) {
    return false;
  }
  if (parent.type === AST_NODE_TYPES.AssignmentExpression) {
    return parent.left === path;
  }
  return (
    parent.type === AST_NODE_TYPES.UpdateExpression ||
    (parent.type === AST_NODE_TYPES.UnaryExpression && parent.operator === DELETE)
  );
}

function mutatorsOf(kind: Kind, members: number): readonly string[] {
  if (members > 1) {
    return [...ARRAY_MUTATORS, ...MAP_MUTATORS, ...SET_MUTATORS];
  }
  const own = { Array: ARRAY_MUTATORS, Map: MAP_MUTATORS, Set: SET_MUTATORS, Object: [] };
  return own[kind];
}

export function mutates(kind: Kind, use: Use): boolean {
  return use.method === undefined
    ? writesMember(use)
    : mutatorsOf(kind, use.members).includes(use.method);
}

export function assignsInto(reference: TSESTree.Node): boolean {
  const call = reference.parent;
  return (
    call?.type === AST_NODE_TYPES.CallExpression &&
    call.callee.type === AST_NODE_TYPES.MemberExpression &&
    nameOf(call.callee.object) === 'Object' &&
    memberName(call.callee) === 'assign' &&
    call.arguments[0] === reference
  );
}

export function discarded({ path, method }: Use): boolean {
  const outer = path.parent?.parent;
  return (
    method === undefined ||
    outer?.type === AST_NODE_TYPES.ExpressionStatement ||
    outer?.type === AST_NODE_TYPES.ArrowFunctionExpression
  );
}

const LOOPS = new Set<AST_NODE_TYPES>([
  AST_NODE_TYPES.WhileStatement,
  AST_NODE_TYPES.DoWhileStatement,
  AST_NODE_TYPES.ForStatement,
]);

function inLoop(node: TSESTree.Node): boolean {
  const boundary = enclosingFunction(node);
  const inner = chainOf<TSESTree.Node>(node.parent, (current) =>
    current === boundary ? undefined : current.parent,
  );
  return inner.some((current) => current !== boundary && LOOPS.has(current.type));
}

export function inFinally(node: TSESTree.Node): boolean {
  return chainOf<TSESTree.Node>(node, (current) => current.parent).some(
    (current) =>
      current.parent?.type === AST_NODE_TYPES.TryStatement && current.parent.finalizer === current,
  );
}

function splicesFromStart([first]: Use['passed']): boolean {
  return first?.type === AST_NODE_TYPES.Literal && first.value === 0;
}

function replaces(use: Use): boolean {
  const { parent } = use.path;
  const appends = parent?.type === AST_NODE_TYPES.AssignmentExpression && parent.operator === '+=';
  return writesMember(use) && !appends;
}

export function empties(use: Use): boolean {
  if (use.method === CLEAR) {
    return true;
  }
  if (use.method === 'pop' || use.method === 'shift') {
    return inLoop(use.path);
  }
  if (use.method === SPLICE) {
    return splicesFromStart(use.passed);
  }
  return use.method === undefined && replaces(use);
}

export function emptiesWhole(use: Use): boolean {
  if (use.method !== undefined) {
    return (use.method === CLEAR || use.method === SPLICE) && empties(use);
  }
  const { path } = use;
  return (
    writesMember(use) &&
    path.type === AST_NODE_TYPES.MemberExpression &&
    nameOf(path.property) === 'length'
  );
}

export function propertyOf(reference: TSESTree.Node): string | undefined {
  const { parent } = reference;
  return parent?.type === AST_NODE_TYPES.MemberExpression &&
    parent.object === reference &&
    !parent.computed
    ? nameOf(parent.property)
    : undefined;
}

export function setsProperty(use: Use): boolean {
  const { parent } = use.path;
  return (
    use.members === 1 &&
    parent?.type === AST_NODE_TYPES.AssignmentExpression &&
    parent.operator === '=' &&
    writesMember(use)
  );
}

export function memoizes(reference: TSESTree.Node, { method }: Use): boolean {
  const fn = enclosingFunction(reference);
  if (fn === undefined || (method !== 'set' && method !== 'add')) {
    return false;
  }
  const inner = [...depthFirst<object>(fn, objectChildren)].filter((node) => isNode(node));
  const looks = inner.some(
    (node) =>
      node.type === AST_NODE_TYPES.CallExpression &&
      node.callee.type === AST_NODE_TYPES.MemberExpression &&
      nameOf(node.callee.object) === nameOf(reference) &&
      ['get', 'has'].includes(memberName(node.callee) ?? ''),
  );
  return (
    looks &&
    inner.some(
      (node) =>
        node.type === AST_NODE_TYPES.IfStatement &&
        [...depthFirst<object>(node, objectChildren)].some(
          (part) => isNode(part) && part.type === AST_NODE_TYPES.ReturnStatement,
        ),
    )
  );
}

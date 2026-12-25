import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  referencesOf,
  isFunctionNode,
  type SourceContext,
} from '../../../analysis/constant-resolution.mts';
import { memberName } from '../../../analysis/test-code-analysis.mts';
import { functionBinding, isNode, nameOf } from '../../../typed/node-views.mts';
import { chainOf, depthFirst, objectChildren } from '../../../../../../../../shared/traversal.mts';
import { lastOf } from '../../../../../../../../shared/lists/lists.mts';
import { chainHasProperty, isTestFunctionChain } from '../../../../test-quality/test-calls.mts';

const HOOKS = new Set(['beforeEach', 'afterEach', 'beforeAll', 'afterAll', 'before', 'after']);
const FLOW_METHODS = new Set([
  'act',
  'then',
  'catch',
  'finally',
  'map',
  'flatMap',
  'forEach',
  'filter',
  'reduce',
  'evaluate',
  'evaluateHandle',
  'waitFor',
  'poll',
  'toPass',
  'step',
]);
export type Given = 'runner' | 'flow' | 'away';
type Call = TSESTree.CallExpression | TSESTree.NewExpression;

export function ancestorsOf(node: TSESTree.Node): TSESTree.Node[] {
  return chainOf<TSESTree.Node>(node.parent, (current) => current.parent);
}

function calleeName(call: TSESTree.CallExpression): string | undefined {
  const { callee } = call;
  return callee.type === AST_NODE_TYPES.Identifier ? callee.name : memberName(callee);
}

function calledOrOwner(node: TSESTree.Node): TSESTree.Node | undefined {
  if (node.type === AST_NODE_TYPES.MemberExpression) {
    return node.object;
  }
  return node.type === AST_NODE_TYPES.CallExpression ? node.callee : undefined;
}

export function rootName(node: TSESTree.Node): string | undefined {
  return nameOf(lastOf(chainOf<TSESTree.Node>(node, calledOrOwner), node));
}

function isHook(name: string, callee: TSESTree.Node): boolean {
  if (!HOOKS.has(name)) {
    return false;
  }
  return (
    callee.type === AST_NODE_TYPES.Identifier ||
    (callee.type === AST_NODE_TYPES.MemberExpression && nameOf(callee.object) === 't')
  );
}

export function given(owner: Call): Given {
  if (owner.type === AST_NODE_TYPES.NewExpression) {
    return nameOf(owner.callee) === 'Promise' ? 'flow' : 'away';
  }
  const name = calleeName(owner) ?? '';
  const runner = isTestFunctionChain(owner.callee) && !chainHasProperty(owner.callee, 'extend');
  if (runner || isHook(name, owner.callee)) {
    return 'runner';
  }
  return FLOW_METHODS.has(name) ? 'flow' : 'away';
}

export function argumentOwner(node: TSESTree.Node): Call | undefined {
  const { parent } = node;
  const called =
    parent?.type === AST_NODE_TYPES.CallExpression || parent?.type === AST_NODE_TYPES.NewExpression;
  return called && parent.arguments.some((argument) => argument === node) ? parent : undefined;
}

export function descendantsOf(node: TSESTree.Node): TSESTree.Node[] {
  return [...depthFirst<object>(node, objectChildren)].filter((current) => isNode(current));
}

function assertsAfter(fn: TSESTree.Node, sleep: TSESTree.Node): boolean {
  return descendantsOf(fn).some(
    (node) =>
      node.range[0] > sleep.range[0] &&
      node.type === AST_NODE_TYPES.CallExpression &&
      ['expect', 'assert'].includes(rootName(node.callee) ?? ''),
  );
}

export function referencesTo(context: SourceContext, id: TSESTree.Identifier): TSESTree.Node[] {
  return referencesOf(context, id, id.name)
    .filter((reference) => reference.isRead())
    .map((reference) => reference.identifier);
}

function isValueOfProperty(node: TSESTree.Node): boolean {
  const { parent } = node;
  if (parent?.type !== AST_NODE_TYPES.Property || parent.value !== node) {
    return false;
  }
  const owner = argumentOwner(parent.parent);
  return owner === undefined || !chainHasProperty(owner.callee, 'extend');
}

function passedOn(reference: TSESTree.Node): boolean {
  const owner = argumentOwner(reference);
  return (owner !== undefined && given(owner) === 'away') || isValueOfProperty(reference);
}

function assignedToMember(fn: TSESTree.Node): boolean {
  const { parent } = fn;
  return (
    parent?.type === AST_NODE_TYPES.AssignmentExpression &&
    parent.left.type === AST_NODE_TYPES.MemberExpression
  );
}

function runByOthers(fn: TSESTree.Node): boolean {
  const { parent } = fn;
  return (
    parent?.type === AST_NODE_TYPES.MethodDefinition ||
    parent?.type === AST_NODE_TYPES.PropertyDefinition ||
    (isFunctionNode(fn) && fn.generator)
  );
}

function isMocked(owner: Call): boolean {
  if (owner.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const name = calleeName(owner) ?? '';
  const { callee } = owner;
  const object =
    callee.type === AST_NODE_TYPES.MemberExpression ? nameOf(callee.object) : undefined;
  return ((object === 'vi' || object === 'jest') && name === 'fn') || name.startsWith('mock');
}

function isKept(fn: TSESTree.Node): boolean {
  const { parent } = fn;
  return (
    parent?.type === AST_NODE_TYPES.ArrayExpression ||
    parent?.type === AST_NODE_TYPES.ReturnStatement ||
    (parent?.type === AST_NODE_TYPES.ArrowFunctionExpression && parent.body === fn)
  );
}

function givenAway(context: SourceContext, fn: TSESTree.Node): boolean {
  if (isKept(fn) || isValueOfProperty(fn) || assignedToMember(fn)) {
    return true;
  }
  const id = functionBinding(fn);
  return id !== undefined && referencesTo(context, id).some(passedOn);
}

function givenTo(owner: Call | undefined): Given | undefined {
  return owner === undefined ? undefined : given(owner);
}

const SLOW_WORK = 'slow-work';

type Verdict = typeof SLOW_WORK | 'waited-for' | 'ask-outer';

function leavesTheTest(context: SourceContext, fn: TSESTree.Node, to?: Given): boolean {
  return to === 'away' || (to === undefined && givenAway(context, fn));
}

function verdictOf(context: SourceContext, fn: TSESTree.Node, sleep: TSESTree.Node): Verdict {
  if (runByOthers(fn)) {
    return SLOW_WORK;
  }
  const owner = argumentOwner(fn);
  const to = givenTo(owner);
  if (to === 'runner') {
    return 'waited-for';
  }
  if (!leavesTheTest(context, fn, to)) {
    return 'ask-outer';
  }
  const slow = (owner !== undefined && isMocked(owner)) || !assertsAfter(fn, sleep);
  return slow ? SLOW_WORK : 'waited-for';
}

export function handedOver(context: SourceContext, node: TSESTree.Node): boolean {
  for (const fn of ancestorsOf(node).filter((ancestor) => isFunctionNode(ancestor))) {
    const verdict = verdictOf(context, fn, node);
    if (verdict !== 'ask-outer') {
      return verdict === SLOW_WORK;
    }
  }
  return false;
}

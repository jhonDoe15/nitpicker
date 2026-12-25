import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  referencesOf,
  isFunctionNode,
  type SourceContext,
} from '../../../analysis/constant-resolution.mts';
import { memberName } from '../../../analysis/test-code-analysis.mts';
import { depthFirst, isNode, nameOf, objectChildren } from '../../../typed/node-views.mts';
import {
  chainHasProperty,
  enclosingFunction,
  isTestFunctionChain,
} from '../../../../test-quality/test-calls.mts';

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
const CHAINED = new Set(['then', 'catch', 'finally']);
const ALL = new Set(['all', 'allSettled']);
const LOOPS = new Set<AST_NODE_TYPES>([
  AST_NODE_TYPES.WhileStatement,
  AST_NODE_TYPES.DoWhileStatement,
  AST_NODE_TYPES.ForStatement,
]);
const MAX_DEPTH = 4;

type Given = 'runner' | 'flow' | 'away';
type Call = TSESTree.CallExpression | TSESTree.NewExpression;

export function ancestorsOf(node: TSESTree.Node): TSESTree.Node[] {
  const ancestors: TSESTree.Node[] = [];
  for (let current = node.parent; Boolean(current); current = current?.parent) {
    ancestors.push(current as TSESTree.Node);
  }
  return ancestors;
}

export function calleeName(call: TSESTree.CallExpression): string | undefined {
  const { callee } = call;
  return callee.type === AST_NODE_TYPES.Identifier ? callee.name : memberName(callee);
}

export function rootName(node: TSESTree.Node): string | undefined {
  let current: TSESTree.Node = node;
  while (
    current.type === AST_NODE_TYPES.MemberExpression ||
    current.type === AST_NODE_TYPES.CallExpression
  ) {
    current = current.type === AST_NODE_TYPES.MemberExpression ? current.object : current.callee;
  }
  return nameOf(current);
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

function given(owner: Call): Given {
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

function argumentOwner(node: TSESTree.Node): Call | undefined {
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

export function declaredId(fn: TSESTree.Node): TSESTree.Identifier | undefined {
  if (fn.type === AST_NODE_TYPES.FunctionDeclaration) {
    return fn.id ?? undefined;
  }
  const { parent } = fn;
  return parent?.type === AST_NODE_TYPES.VariableDeclarator &&
    parent.init === fn &&
    parent.id.type === AST_NODE_TYPES.Identifier
    ? parent.id
    : undefined;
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
  const id = declaredId(fn);
  return id !== undefined && referencesTo(context, id).some(passedOn);
}

function givenTo(owner: Call | undefined): Given | undefined {
  return owner === undefined ? undefined : given(owner);
}

function playsSlowWork(
  context: SourceContext,
  fn: TSESTree.Node,
  sleep: TSESTree.Node,
): boolean | undefined {
  if (runByOthers(fn)) {
    return true;
  }
  const owner = argumentOwner(fn);
  const to = givenTo(owner);
  if (to === 'runner') {
    return false;
  }
  if (to !== 'away' && !(to === undefined && givenAway(context, fn))) {
    return undefined;
  }
  return (owner !== undefined && isMocked(owner)) || !assertsAfter(fn, sleep);
}

export function handedOver(context: SourceContext, node: TSESTree.Node): boolean {
  for (const fn of ancestorsOf(node).filter((ancestor) => isFunctionNode(ancestor))) {
    const verdict = playsSlowWork(context, fn, node);
    if (verdict !== undefined) {
      return verdict;
    }
  }
  return false;
}

export function chained(node: TSESTree.Node): TSESTree.Node {
  let current = node;
  for (;;) {
    const member = current.parent;
    if (
      member?.type !== AST_NODE_TYPES.MemberExpression ||
      member.object !== current ||
      !CHAINED.has(memberName(member) ?? '') ||
      member.parent.type !== AST_NODE_TYPES.CallExpression
    ) {
      return current;
    }
    current = member.parent;
  }
}

function joinedInAll(node: TSESTree.Node): boolean {
  const { parent } = node;
  const call = parent?.type === AST_NODE_TYPES.ArrayExpression ? argumentOwner(parent) : undefined;
  return (
    call?.type === AST_NODE_TYPES.CallExpression &&
    call.callee.type === AST_NODE_TYPES.MemberExpression &&
    nameOf(call.callee.object) === 'Promise' &&
    ALL.has(memberName(call.callee) ?? '')
  );
}

function isArrowBody(value: TSESTree.Node, parent?: TSESTree.Node): parent is TSESTree.Node {
  return parent?.type === AST_NODE_TYPES.ArrowFunctionExpression && parent.body === value;
}

function keptIn(value: TSESTree.Node, parent?: TSESTree.Node): TSESTree.Identifier | undefined {
  return parent?.type === AST_NODE_TYPES.VariableDeclarator &&
    parent.init === value &&
    parent.id.type === AST_NODE_TYPES.Identifier
    ? parent.id
    : undefined;
}

function handedStraightBack(value: TSESTree.Node, parent?: TSESTree.Node): boolean {
  return (
    parent?.type === AST_NODE_TYPES.AwaitExpression ||
    parent?.type === AST_NODE_TYPES.ReturnStatement ||
    joinedInAll(value)
  );
}

export function waited(context: SourceContext, node: TSESTree.Node, depth = 0): boolean {
  const value = chained(node);
  const { parent } = value;
  if (handedStraightBack(value, parent)) {
    return true;
  }
  if (isArrowBody(value, parent)) {
    const owner = argumentOwner(parent);
    return owner !== undefined && given(owner) !== 'away';
  }
  const id = keptIn(value, parent);
  return (
    depth < MAX_DEPTH &&
    id !== undefined &&
    referencesTo(context, id).some((reference) => waited(context, reference, depth + 1))
  );
}

function waitsForACondition(looped: TSESTree.Node): boolean {
  if (
    looped.type === AST_NODE_TYPES.WhileStatement ||
    looped.type === AST_NODE_TYPES.DoWhileStatement
  ) {
    return true;
  }
  return (
    looped.type === AST_NODE_TYPES.ForStatement &&
    (looped.test?.type === AST_NODE_TYPES.LogicalExpression ||
      descendantsOf(looped).some(
        (node) =>
          node.type === AST_NODE_TYPES.BreakStatement ||
          node.type === AST_NODE_TYPES.ReturnStatement,
      ))
  );
}

export function polls(node: TSESTree.Node): boolean {
  const boundary = enclosingFunction(node);
  const ancestors = ancestorsOf(node);
  const inside =
    boundary === undefined ? ancestors : ancestors.slice(0, ancestors.indexOf(boundary));
  return inside.some(waitsForACondition);
}

export function polled(node: TSESTree.Node): boolean {
  const boundary = enclosingFunction(node);
  const ancestors = ancestorsOf(node);
  const inside =
    boundary === undefined ? ancestors : ancestors.slice(0, ancestors.indexOf(boundary));
  return inside.some((ancestor) => LOOPS.has(ancestor.type));
}

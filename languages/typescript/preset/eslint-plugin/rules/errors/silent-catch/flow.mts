import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { ancestorsOf } from '../../analysis/ancestry/ancestry.mts';
import { chainEnd } from '../../lifecycles/scope/close-scopes.mts';
import { TYPE_WRAPPERS } from '../../typed/syntax-views.mts';
import { branchesLog, CONVERTER, isLog } from './logs.mts';
import { SHAPE_MEMBERS } from './kinds.mts';
import { lastName, memberName, subtree, unwrap } from './support/names.mts';
import { collectsLocally, localVariable, variableOf } from './support/scope.mts';
import type { SourceCode } from '../../typed/node-views.mts';

const COMPARISONS: ReadonlySet<string> = new Set([
  '===',
  '!==',
  '==',
  '!=',
  '<',
  '>',
  '<=',
  '>=',
  'instanceof',
]);
const CARRIERS: ReadonlySet<string> = new Set<string>([
  ...TYPE_WRAPPERS,
  AST_NODE_TYPES.MemberExpression,
  AST_NODE_TYPES.LogicalExpression,
  AST_NODE_TYPES.AwaitExpression,
  AST_NODE_TYPES.SpreadElement,
  AST_NODE_TYPES.TemplateLiteral,
  AST_NODE_TYPES.ArrayExpression,
  AST_NODE_TYPES.ObjectExpression,
  AST_NODE_TYPES.Property,
  AST_NODE_TYPES.SequenceExpression,
  AST_NODE_TYPES.ConditionalExpression,
]);
const TEXT_METHODS: ReadonlySet<string> = new Set([
  'toString',
  'toJSON',
  'trim',
  'slice',
  'substring',
  'split',
  'join',
  'replace',
  'replaceAll',
  'concat',
  'toUpperCase',
  'toLowerCase',
  'padEnd',
  'at',
]);
const MONITORING = new RegExp(
  [
    '^(?:capture|report|record|track|notify|send|emit|publish|dispatch|store|save|persist|enqueue',
    '|queue|add|push|set|increment|count|metric|audit|alert|handle)|^on[A-Z]',
  ].join(''),
  'u',
);
const PASSING: ReadonlySet<string> = new Set<string>([
  ...CARRIERS,
  AST_NODE_TYPES.BinaryExpression,
  AST_NODE_TYPES.UnaryExpression,
]);

type Flow = {
  readonly sourceCode: SourceCode;
  readonly handler: TSESTree.CatchClause;
  readonly seen: Set<TSESLint.Scope.Variable>;
};

type Step = readonly TSESTree.Node[] | 'used';

function isAbsent(side: TSESTree.Node): boolean {
  const value = unwrap(side);
  return (
    (value.type === AST_NODE_TYPES.Literal && value.raw === 'null') ||
    (value.type === AST_NODE_TYPES.Identifier && value.name === 'undefined') ||
    (value.type === AST_NODE_TYPES.UnaryExpression && value.operator === 'typeof')
  );
}

function isShapeOrText(comparison: TSESTree.BinaryExpression): boolean {
  if (!COMPARISONS.has(comparison.operator)) {
    return true;
  }
  if (comparison.operator === 'instanceof') {
    return lastName(comparison.right) === 'Error';
  }
  return [comparison.left, comparison.right].some(isAbsent);
}

function readsOf(flow: Flow, variable: TSESLint.Scope.Variable): TSESTree.Node[] {
  if (flow.seen.has(variable)) {
    return [];
  }
  flow.seen.add(variable);
  return variable.references
    .filter((reference) => reference.isRead())
    .map((reference): TSESTree.Node => reference.identifier)
    .filter((read) => !isCollection(flow, read));
}

function isCollection(flow: Flow, read: TSESTree.Node): boolean {
  const member = read.parent;
  const call = member?.type === AST_NODE_TYPES.MemberExpression ? member.parent : undefined;
  return (
    call?.type === AST_NODE_TYPES.CallExpression &&
    collectsLocally(flow.sourceCode, call, flow.handler)
  );
}

function insideLog(flow: Flow, call: TSESTree.Node): boolean {
  let inner = call;
  for (const outer of ancestorsOf(call)) {
    if ([inner.type, outer.type].includes(AST_NODE_TYPES.AwaitExpression)) {
      return false;
    }
    const given = outer.type === AST_NODE_TYPES.CallExpression && outer.callee !== inner;
    if (given && isLog(flow.sourceCode, outer)) {
      return true;
    }
    if (outer.type !== AST_NODE_TYPES.CallExpression && !PASSING.has(outer.type)) {
      return false;
    }
    inner = outer;
  }
  return false;
}

function isFlag(node: TSESTree.Node): boolean {
  const name = memberName(node);
  return name !== undefined && !SHAPE_MEMBERS.has(name);
}

function readsFlag(flow: Flow, test: TSESTree.Node): boolean {
  const declared = flow.sourceCode.getDeclaredVariables(flow.handler);
  const caught = new Set(declared.map(({ name }) => name));
  return subtree(test).some(
    (node) =>
      node.type === AST_NODE_TYPES.MemberExpression &&
      isFlag(node) &&
      caught.has(lastName(unwrap(node.object)) ?? ''),
  );
}

function callStep(flow: Flow, call: TSESTree.CallExpression, value: TSESTree.Node): Step {
  if (call.callee === value) {
    return TEXT_METHODS.has(memberName(value) ?? '') ? [call] : 'used';
  }
  return isLog(flow.sourceCode, call) ? [] : argumentStep(flow, call);
}

function argumentStep(flow: Flow, call: TSESTree.CallExpression): Step {
  const name = lastName(call.callee);
  const formats = name !== undefined && !MONITORING.test(name) && insideLog(flow, call);
  if (formats || CONVERTER.test(name ?? '')) {
    return [call];
  }
  const list = collectedInto(flow, call);
  return list === undefined ? 'used' : readsOf(flow, list);
}

function collectedInto(
  flow: Flow,
  call: TSESTree.CallExpression,
): TSESLint.Scope.Variable | undefined {
  const { callee } = call;
  return callee.type === AST_NODE_TYPES.MemberExpression &&
    collectsLocally(flow.sourceCode, call, flow.handler)
    ? variableOf(flow.sourceCode, unwrap(callee.object))
    : undefined;
}

function negated(node: TSESTree.Node): TSESTree.Node | undefined {
  return node.type === AST_NODE_TYPES.UnaryExpression ? unwrap(node.argument) : undefined;
}

function branchingStep(flow: Flow, statement: TSESTree.IfStatement): Step {
  const { test } = statement;
  const tested = chainEnd(unwrap(test), negated);
  const branches = [statement.consequent, statement.alternate].filter((each) => each !== null);
  const onlyLogged =
    !isFlag(tested) &&
    !readsFlag(flow, test) &&
    branches.every((branch) => branchesLog(flow.sourceCode, branch, flow.handler));
  return onlyLogged ? [] : 'used';
}

function assignmentStep(
  flow: Flow,
  assignment: TSESTree.AssignmentExpression,
  value: TSESTree.Node,
): Step {
  if (assignment.right !== value) {
    return [];
  }
  const target = unwrap(assignment.left);
  const local = localVariable(flow.sourceCode, target, flow.handler);
  return local === undefined ? 'used' : readsOf(flow, local);
}

function patternStep(flow: Flow, pattern: TSESTree.Node): Step {
  return subtree(pattern).flatMap((node) => {
    const local =
      node.type === AST_NODE_TYPES.Identifier
        ? localVariable(flow.sourceCode, node, flow.handler)
        : undefined;
    return local === undefined ? [] : readsOf(flow, local);
  });
}

function unaryStep(unary: TSESTree.UnaryExpression): Step {
  if (unary.operator === 'void') {
    return [];
  }
  return unary.parent.type === AST_NODE_TYPES.ExpressionStatement ? 'used' : [unary];
}

function stepFrom(flow: Flow, value: TSESTree.Node): Step {
  const { parent } = value;
  if (parent === undefined || parent.type === AST_NODE_TYPES.ExpressionStatement) {
    return [];
  }
  if (CARRIERS.has(parent.type)) {
    return [parent];
  }
  if (parent.type === AST_NODE_TYPES.UnaryExpression) {
    return unaryStep(parent);
  }
  if (parent.type === AST_NODE_TYPES.BinaryExpression) {
    return isShapeOrText(parent) ? [parent] : 'used';
  }
  if (parent.type === AST_NODE_TYPES.CallExpression) {
    return callStep(flow, parent, value);
  }
  return statementStep(flow, parent, value);
}

function statementStep(flow: Flow, parent: TSESTree.Node, value: TSESTree.Node): Step {
  if (parent.type === AST_NODE_TYPES.NewExpression) {
    return parent.parent.type === AST_NODE_TYPES.ExpressionStatement ? 'used' : [parent];
  }
  if (parent.type === AST_NODE_TYPES.IfStatement) {
    return branchingStep(flow, parent);
  }
  if (parent.type === AST_NODE_TYPES.VariableDeclarator) {
    return patternStep(flow, parent.id);
  }
  if (parent.type === AST_NODE_TYPES.AssignmentExpression) {
    return assignmentStep(flow, parent, value);
  }
  return 'used';
}

export function isUsed(
  sourceCode: SourceCode,
  handler: TSESTree.CatchClause,
  references: readonly TSESTree.Node[],
): boolean {
  const flow: Flow = { sourceCode, handler, seen: new Set() };
  const pending = [...references];
  for (const value of pending) {
    const step = stepFrom(flow, value);
    if (step === 'used') {
      return true;
    }
    for (const next of step) {
      pending.push(next);
    }
  }
  return false;
}

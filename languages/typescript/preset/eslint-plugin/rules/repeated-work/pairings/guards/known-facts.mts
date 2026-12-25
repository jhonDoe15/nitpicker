import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  calleeName,
  isLeavingCall,
  throwingNames,
} from '../../../null-branches/branch-calls/leaving-calls.mts';
import { endsByLeaving } from '../../../support/flow/guard-forms.mts';
import type { SourceCode } from '../../../typed/node-views.mts';
import { ancestorsOf } from '../../../analysis/ancestry/ancestry.mts';
import { unwrapped } from '../../../typed/syntax-views.mts';
import { statementsBefore } from './statements.mts';

type Test = { readonly test: TSESTree.Node; readonly isTrue: boolean };

export type Fact = {
  readonly left: TSESTree.Node;
  readonly operator: string | undefined;
  readonly right: TSESTree.Node | undefined;
  readonly since: TSESTree.Node;
};

export const TRUTHY = 'truthy';
export const FALSY = 'falsy';

const OPPOSITES = new Map([
  ['===', '!=='],
  ['!==', '==='],
  ['<', '>='],
  ['>=', '<'],
  ['>', '<='],
  ['<=', '>'],
]);
const ASSERTIONS = new Set(['assert', 'invariant', 'ok']);
const EQUALITIES = new Set(['equal', 'strictEqual']);

export function endsHere(sourceCode: SourceCode, branch: TSESTree.Node): boolean {
  const last = branch.type === AST_NODE_TYPES.BlockStatement ? branch.body.at(-1) : branch;
  return (
    endsByLeaving(branch) ||
    (last?.type === AST_NODE_TYPES.ExpressionStatement &&
      isLeavingCall(last.expression, { sourceCode, throwers: throwingNames(sourceCode.ast) }))
  );
}

function innerTests({ test, isTrue }: Test): Test[] {
  if (test.type === AST_NODE_TYPES.UnaryExpression && test.operator === '!') {
    return [{ test: test.argument, isTrue: !isTrue }];
  }
  return test.type === AST_NODE_TYPES.LogicalExpression && test.operator === (isTrue ? '&&' : '||')
    ? [test.left, test.right].map((side) => ({ test: side, isTrue }))
    : [];
}

function factOf({ test, isTrue }: Test, since: TSESTree.Node): Fact {
  if (test.type !== AST_NODE_TYPES.BinaryExpression) {
    return { left: test, operator: isTrue ? TRUTHY : FALSY, right: undefined, since };
  }
  const { left, right } = test;
  const written = /^[!=]=$/u.test(test.operator) ? `${test.operator}=` : test.operator;
  return { left, operator: isTrue ? written : OPPOSITES.get(written), right, since };
}

function factsOf(start: Test, since: TSESTree.Node): Fact[] {
  const tests = [start];
  const facts: Fact[] = [];
  for (const each of tests) {
    const inner = innerTests(each);
    for (const test of inner) {
      tests.push(test);
    }
    if (inner.length === 0) {
      facts.push(factOf(each, since));
    }
  }
  return facts;
}

function guardedSide(
  { left, operator, right }: TSESTree.LogicalExpression,
  node: TSESTree.Node,
): Test | undefined {
  return right === node && operator !== '??'
    ? { test: left, isTrue: operator === '&&' }
    : undefined;
}

function enclosingTest(node: TSESTree.Node): Test | undefined {
  const { parent } = node;
  if (
    parent?.type === AST_NODE_TYPES.IfStatement ||
    parent?.type === AST_NODE_TYPES.ConditionalExpression
  ) {
    return parent.test === node
      ? undefined
      : { test: parent.test, isTrue: parent.consequent === node };
  }
  return parent?.type === AST_NODE_TYPES.LogicalExpression ? guardedSide(parent, node) : undefined;
}

function assertedFacts(statement: TSESTree.ExpressionStatement): Fact[] {
  const call = unwrapped(statement.expression);
  const name = call.type === AST_NODE_TYPES.CallExpression ? calleeName(call) : undefined;
  const [left, right] = call.type === AST_NODE_TYPES.CallExpression ? call.arguments : [];
  if (name === undefined || left === undefined) {
    return [];
  }
  if (ASSERTIONS.has(name)) {
    return factsOf({ test: left, isTrue: true }, statement);
  }
  return EQUALITIES.has(name) ? [{ left, operator: '===', right, since: statement }] : [];
}

function factsAfter(sourceCode: SourceCode, statement: TSESTree.Statement): Fact[] {
  if (statement.type === AST_NODE_TYPES.ExpressionStatement) {
    return assertedFacts(statement);
  }
  if (statement.type !== AST_NODE_TYPES.IfStatement) {
    return [];
  }
  const { test, consequent, alternate } = statement;
  if (endsHere(sourceCode, consequent)) {
    return factsOf({ test, isTrue: false }, statement);
  }
  return alternate !== null && endsHere(sourceCode, alternate)
    ? factsOf({ test, isTrue: true }, statement)
    : [];
}

export function factsAt(sourceCode: SourceCode, at: TSESTree.Node): Fact[] {
  const around = [at, ...ancestorsOf(at)]
    .map(enclosingTest)
    .filter((test) => test !== undefined)
    .flatMap((test) => factsOf(test, test.test));
  const before = statementsBefore(at).flatMap((statement) => factsAfter(sourceCode, statement));
  return [...around, ...before];
}

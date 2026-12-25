import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { resolveFunction } from '../../../analysis/constant-resolution.mts';
import { unwrapped, type Context } from '../../../security/security-values.mts';
import { constantInitializer } from '../../../analysis/ancestry/ancestry.mts';
import { isFunction, type FunctionNode } from '../../../typed/syntax-views.mts';
import { hasPlainSteps } from './plain-steps.mts';
import { isDefinedIn, readsAny, within } from './read-names.mts';
import {
  comparisonVerdict,
  equals,
  namedVerdict,
  presenceVerdict,
  searchVerdict,
  type Failure,
} from './service-failures.mts';

const EITHER = 'either';
const UNSURE = 'unknown';
export type Answer = 'yes' | 'no' | typeof EITHER | typeof UNSURE;
export type Reading = {
  readonly context: Context;
  readonly failure: Failure;
  readonly sources: readonly TSESTree.Node[];
  readonly bail: string | undefined;
  readonly steps: number;
  readonly budget: { left: number };
};
export type Paths = {
  readonly goesOn: boolean;
  readonly unknown: boolean;
  readonly exits: readonly TSESTree.Node[];
};

const EXITS = new Set<string>([
  AST_NODE_TYPES.BreakStatement,
  AST_NODE_TYPES.ContinueStatement,
  AST_NODE_TYPES.ReturnStatement,
  AST_NODE_TYPES.ThrowStatement,
]);
const MAX_STEPS = 4;
const GOES_ON: Paths = { goesOn: true, unknown: false, exits: [] };
const UNKNOWN: Paths = { goesOn: false, unknown: true, exits: [] };
const OPPOSITE = { yes: 'no', no: 'yes', [EITHER]: EITHER, [UNSURE]: UNSURE } as const;

function merged(answers: readonly Answer[]): Answer {
  const [first] = answers;
  if (first === undefined || answers.includes(UNSURE)) {
    return UNSURE;
  }
  return answers.every((answer) => answer === first) ? first : EITHER;
}

function logicalAnswer(reading: Reading, node: TSESTree.LogicalExpression): Answer {
  const decides = node.operator === '&&' ? 'no' : 'yes';
  const answers = [answerOf(reading, node.left), answerOf(reading, node.right)];
  if (node.operator === '??') {
    return UNSURE;
  }
  if (answers.includes(decides)) {
    return decides;
  }
  return answers.every((answer) => answer === OPPOSITE[decides])
    ? OPPOSITE[decides]
    : merged([...answers, EITHER]);
}

function convertedValue({ callee, arguments: given }: TSESTree.CallExpression) {
  return callee.type === AST_NODE_TYPES.Identifier && callee.name === 'Boolean'
    ? given[0]
    : undefined;
}

function calledAnswer(reading: Reading, node: TSESTree.CallExpression): Answer {
  const { context, failure } = reading;
  const converted = convertedValue(node);
  if (converted !== undefined) {
    return answerOf(reading, converted);
  }
  const called = resolveFunction(context, unwrapped(node.callee));
  if (called === undefined || !isFunction(called)) {
    return searchVerdict(context, node, failure) ?? UNSURE;
  }
  const isSwitched = node.arguments.some(
    (argument) => argument.type === AST_NODE_TYPES.Literal && typeof argument.value === 'boolean',
  );
  if (isSwitched) {
    return UNSURE;
  }
  const answer = functionAnswer(
    { ...reading, sources: givenSources(reading, node, called) },
    called,
  );
  return answer === UNSURE ? (namedVerdict(node.callee, failure) ?? answer) : answer;
}

function givenSources(
  { context, sources }: Reading,
  node: TSESTree.CallExpression,
  called: FunctionNode,
): TSESTree.Node[] {
  return called.params.filter((_, index) => {
    const argument = node.arguments[index];
    return argument !== undefined && readsAny(context, argument, sources);
  });
}

function namedAnswer(reading: Reading, node: TSESTree.Node): Answer {
  const { context, failure } = reading;
  const value =
    node.type === AST_NODE_TYPES.Identifier && reading.steps < MAX_STEPS
      ? constantInitializer(context.sourceCode, node)
      : undefined;
  if (value !== undefined) {
    return answerOf({ ...reading, steps: reading.steps + 1 }, value);
  }
  const isFailure = reading.sources.some((source) => isDefinedIn(context, node, source));
  return isFailure ? 'yes' : (namedVerdict(node, failure) ?? UNSURE);
}

function readAnswer(reading: Reading, node: TSESTree.Node): Answer {
  const { context, failure } = reading;
  if (node.type === AST_NODE_TYPES.BinaryExpression) {
    return comparisonVerdict(context, node, failure) ?? UNSURE;
  }
  if (node.type === AST_NODE_TYPES.CallExpression) {
    return calledAnswer(reading, node);
  }
  if (node.type === AST_NODE_TYPES.MemberExpression) {
    return presenceVerdict(node, failure) ?? UNSURE;
  }
  return namedAnswer(reading, node);
}

function answerOf(reading: Reading, test: TSESTree.Node): Answer {
  const node = unwrapped(test);
  if (node.type === AST_NODE_TYPES.Literal && typeof node.value === 'boolean') {
    return node.value ? 'yes' : 'no';
  }
  if (node.type === AST_NODE_TYPES.UnaryExpression && node.operator === '!') {
    return OPPOSITE[answerOf(reading, node.argument)];
  }
  if (node.type === AST_NODE_TYPES.LogicalExpression) {
    return logicalAnswer(reading, node);
  }
  return readsAny(reading.context, node, reading.sources) ? readAnswer(reading, node) : EITHER;
}

function joined(paths: readonly Paths[]): Paths {
  return {
    goesOn: paths.some(({ goesOn }) => goesOn),
    unknown: paths.some(({ unknown }) => unknown),
    exits: paths.flatMap(({ exits }) => exits),
  };
}

function hasExit(context: Context, node: TSESTree.Node): boolean {
  return within(context, node).some((each) => EXITS.has(each.type));
}

function isPlain(context: Context, node: TSESTree.Node): boolean {
  return !hasExit(context, node) && hasPlainSteps(context, node);
}

function ifPaths(reading: Reading, node: TSESTree.IfStatement): Paths {
  if (isPlain(reading.context, node)) {
    return GOES_ON;
  }
  const answer = answerOf(reading, node.test);
  const taken = answer === 'no' ? [] : [pathsOf(reading, [node.consequent])];
  const other = node.alternate === null ? GOES_ON : pathsOf(reading, [node.alternate]);
  return answer === UNSURE ? UNKNOWN : joined(answer === 'yes' ? taken : [...taken, other]);
}

function switchPaths(reading: Reading, node: TSESTree.SwitchStatement): Paths {
  const { context, failure } = reading;
  const verdicts = node.cases.map(({ test }) =>
    test === null ? 'no' : equals(context, { value: node.discriminant, literal: test }, failure),
  );
  const chosen = verdicts.indexOf('yes');
  const start = chosen === -1 ? node.cases.findIndex(({ test }) => test === null) : chosen;
  if (!readsAny(context, node.discriminant, reading.sources)) {
    return isPlain(context, node) ? GOES_ON : UNKNOWN;
  }
  if (verdicts.includes(undefined)) {
    return UNKNOWN;
  }
  const run = start === -1 ? [] : node.cases.slice(start).flatMap(({ consequent }) => consequent);
  const paths = pathsOf(reading, run);
  const breaks = paths.exits.filter(({ type }) => type === AST_NODE_TYPES.BreakStatement);
  return {
    goesOn: paths.goesOn || breaks.length > 0,
    unknown: paths.unknown,
    exits: paths.exits.filter(({ type }) => type !== AST_NODE_TYPES.BreakStatement),
  };
}

function isBail({ bail }: Reading, node: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.ExpressionStatement &&
    node.expression.type === AST_NODE_TYPES.CallExpression &&
    node.expression.callee.type === AST_NODE_TYPES.Identifier &&
    node.expression.callee.name === bail
  );
}

function statementPaths(reading: Reading, node: TSESTree.Node): Paths {
  if (EXITS.has(node.type) || isBail(reading, node)) {
    return { goesOn: false, unknown: false, exits: [node] };
  }
  if (node.type === AST_NODE_TYPES.BlockStatement) {
    return pathsOf(reading, node.body);
  }
  if (node.type === AST_NODE_TYPES.IfStatement) {
    return ifPaths(reading, node);
  }
  if (node.type === AST_NODE_TYPES.SwitchStatement) {
    return switchPaths(reading, node);
  }
  return isPlain(reading.context, node) ? GOES_ON : UNKNOWN;
}

export function pathsOf(reading: Reading, statements: readonly TSESTree.Node[]): Paths {
  const found: Paths[] = [];
  for (const statement of statements) {
    const paths = statementPaths(reading, statement);
    found.push({ ...paths, goesOn: false });
    if (!paths.goesOn) {
      return joined(found);
    }
  }
  return joined([...found, GOES_ON]);
}

export function functionAnswer(reading: Reading, fn: FunctionNode): Answer {
  const { budget } = reading;
  const next = { ...reading, steps: reading.steps + 1 };
  budget.left -= 1;
  if (next.steps > MAX_STEPS || budget.left < 0) {
    return UNSURE;
  }
  if (fn.body.type !== AST_NODE_TYPES.BlockStatement) {
    return answerOf(next, fn.body);
  }
  const paths = pathsOf(next, fn.body.body);
  const answers = paths.exits.map((exit): Answer =>
    exit.type === AST_NODE_TYPES.ReturnStatement && exit.argument !== null
      ? answerOf(next, exit.argument)
      : 'no',
  );
  const ends: Answer[] = paths.goesOn ? ['no'] : [];
  return paths.unknown ? UNSURE : merged([...answers, ...ends]);
}

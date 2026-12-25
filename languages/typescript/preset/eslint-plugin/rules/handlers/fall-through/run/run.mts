import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { ancestorsOf } from '../../../analysis/ancestry/ancestry.mts';
import { enclosingFunction } from '../../../typed/syntax-views.mts';
import { isAnyAnswer, type Answer } from '../answers/answers.mts';
import { isPosition, isSettling } from '../answers/options.mts';
import { begins } from '../answers/response.mts';
import type { Branch } from '../branches.mts';
import { assignedFact, repeats, verdictOf } from '../conditions.mts';
import { bare, shownText, subtree, writtenIn, type File } from '../file-view.mts';
import { answersAgain, awaits, hasWork } from '../work/work.mts';
import { assume } from './assume.mts';
import { stagesAfter } from './stages.mts';
import { forget, handed, learn, settled, type State } from './state.mts';

type States = readonly State[];
type Assigned = { readonly target: TSESTree.Node; readonly value: TSESTree.Node | undefined };
export type Met = {
  readonly works: Set<TSESTree.Node>;
  answersAgain: boolean;
  keepsAnAnswerAway: boolean;
};
export type Run = {
  readonly file: File;
  readonly answer: Answer;
  readonly branch: Branch;
  readonly scope: TSESTree.Node;
  readonly met: Met;
  readonly open: Set<TSESTree.Node>;
  isCounting: boolean;
  isBegunEnough: boolean;
  quiet: number;
  lastAnswer: number | undefined;
};

export function newRun(file: File, answer: Answer, branch: Branch): Run {
  return {
    file,
    answer,
    branch,
    scope: enclosingFunction(branch.node)?.body ?? branch.node,
    met: { works: new Set(), answersAgain: false, keepsAnAnswerAway: false },
    open: new Set(),
    isCounting: false,
    isBegunEnough: false,
    quiet: 0,
    lastAnswer: undefined,
  };
}

export function stepsOf({ file, scope }: Run): number {
  return file.steps.get(scope) ?? 0;
}

export function forgetAll(states: States, written: ReadonlySet<string>): States {
  return states.map((state) => forget(state, written));
}

export function takeBack(states: States): States {
  return states.map((state) => (state.stage === 'handed' ? { ...state, stage: 'open' } : state));
}

function belongsToTest({ file, answer, branch }: Run, expression: TSESTree.Node): boolean {
  return isPosition(file, branch, expression) || isSettling(file, { branch, answer }, expression);
}

function countWork(
  run: Run,
  at: { readonly statement: TSESTree.Node; readonly expression: TSESTree.Node },
  states: States,
): void {
  const { file, answer, met } = run;
  if (!run.isCounting || run.quiet > 0 || belongsToTest(run, at.expression)) {
    return;
  }
  for (const state of states.filter(({ stage }) => stage === 'answered')) {
    const look = { file, answer, state };
    if (hasWork(look, at.expression)) {
      met.works.add(at.statement);
    }
    met.answersAgain ||= answersAgain(look, at.expression);
  }
}

export function pass(run: Run, expression: TSESTree.Node, states: States): States {
  const { file } = run;
  const written = writtenIn(file, expression);
  const after = states.flatMap((state) =>
    stagesAfter(file, expression, state.stage).map((stage) => forget({ ...state, stage }, written)),
  );
  return run.isBegunEnough && begins(file, expression) ? handed(after) : after;
}

export function evaluate(
  run: Run,
  at: { readonly statement: TSESTree.Node; readonly expression: TSESTree.Node },
  states: States,
): States {
  countWork(run, at, states);
  return pass(run, at.expression, states);
}

export function evaluateTest(
  run: Run,
  at: { readonly statement: TSESTree.Node; readonly expression: TSESTree.Node },
  states: States,
): States {
  if (awaits(at.expression)) {
    countWork(run, at, states);
  }
  return pass(run, at.expression, states);
}

function assign({ file }: Run, { target, value }: Assigned, states: States): States {
  if (
    target.type !== AST_NODE_TYPES.Identifier &&
    target.type !== AST_NODE_TYPES.MemberExpression
  ) {
    return states;
  }
  const fact = assignedFact(file, target, value);
  return states.map((state) => learn(state, fact));
}

export function declare(run: Run, statement: TSESTree.VariableDeclaration, before: States): States {
  let states = before;
  for (const declarator of statement.declarations) {
    const { id, init } = declarator;
    if (init !== null) {
      states = evaluate(run, { statement, expression: init }, states);
    }
    states = forgetAll(states, writtenIn(run.file, declarator));
    states = assign(run, { target: id, value: init ?? undefined }, states);
  }
  return states;
}

export function runExpression(
  run: Run,
  statement: TSESTree.ExpressionStatement,
  before: States,
): States {
  const { expression } = statement;
  const states = evaluate(run, { statement, expression }, before);
  if (shownText(run.file, bare(expression)).startsWith('process.exit(')) {
    return [];
  }
  return expression.type === AST_NODE_TYPES.AssignmentExpression && expression.operator === '='
    ? assign(run, { target: expression.left, value: expression.right }, states)
    : states;
}

function isCaught(node: TSESTree.Node, scope: TSESTree.Node): boolean {
  const around = ancestorsOf(node);
  return around
    .slice(0, around.indexOf(scope))
    .some(({ type }) => type === AST_NODE_TYPES.CatchClause);
}

function answersAfter(run: Run, statement: TSESTree.Node): boolean {
  const fn = enclosingFunction(statement);
  const { scope } = run;
  run.lastAnswer ??= subtree(scope)
    .filter(
      (node) =>
        isAnyAnswer(run.file, node) && enclosingFunction(node) === fn && !isCaught(node, scope),
    )
    .reduce((last, node) => Math.max(last, node.range[0]), 0);
  return run.lastAnswer >= statement.range[0];
}

export function split(
  run: Run,
  at: { readonly statement: TSESTree.Node; readonly test: TSESTree.Node },
  states: States,
): { readonly held: States; readonly failed: States } {
  const { file, answer, met } = run;
  const sides = states.map((state) => {
    const verdict = verdictOf(file, at.test, state);
    if (verdict !== 'unknown' && run.isCounting) {
      met.keepsAnAnswerAway ||= answersAfter(run, at.statement);
    }
    return { state, verdict };
  });
  const held = sides.filter(({ verdict }) => verdict !== 'fails');
  const failed = sides.filter(({ verdict }) => verdict !== 'holds');
  return {
    held: settled(held.map(({ state }) => assume(file, at.test, { holds: true, state, answer }))),
    failed: settled(
      failed.map(({ state }) => assume(file, at.test, { holds: false, state, answer })),
    ),
  };
}

export function returned(run: Run, statement: TSESTree.ReturnStatement, states: States): States {
  const { argument } = statement;
  if (argument === null) {
    return states;
  }
  const { node } = run.branch;
  const isRepeated =
    node.type === AST_NODE_TYPES.IfStatement && repeats(run.file, argument, node.test);
  if (!isRepeated) {
    countWork(run, { statement, expression: argument }, states);
  }
  return pass(run, argument, states);
}

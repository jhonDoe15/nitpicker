import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { enclosingFunction, isFunction } from '../../../typed/syntax-views.mts';
import { answerOf, type Answer } from '../answers/answers.mts';
import { isOptional } from '../answers/options.mts';
import { awaitedCatch, awaitedTarget, type Branch, type Kind } from '../branches.mts';
import { heldFact } from '../conditions.mts';
import { bare, isNullish, shownText, type File } from '../file-view.mts';
import type { Exit } from '../run/flow.mts';
import { newRun, stepsOf, type Met, type Run } from '../run/run.mts';
import { forget, learn, settled, START, type State } from '../run/state.mts';
import { runList } from '../run/statements.mts';
import { arrive, climb } from './way.mts';

const MOST_STEPS = 100_000;

export type Candidate = {
  readonly place: TSESTree.Node;
  readonly expression: TSESTree.Node;
  readonly answer: Answer;
};

function candidateExpression(node: TSESTree.Node): TSESTree.Node | undefined {
  if (node.type === AST_NODE_TYPES.ExpressionStatement) {
    return node.expression;
  }
  if (node.type === AST_NODE_TYPES.ReturnStatement) {
    const isCallback = awaitedCatch(enclosingFunction(node)) !== undefined;
    return isCallback ? (node.argument ?? undefined) : undefined;
  }
  return node.type === AST_NODE_TYPES.ArrowFunctionExpression &&
    node.body.type !== AST_NODE_TYPES.BlockStatement &&
    awaitedCatch(node) !== undefined
    ? node.body
    : undefined;
}

export function candidateOf(file: File, node: TSESTree.Node): Candidate | undefined {
  const expression = candidateExpression(node);
  const answer = expression && answerOf(file, expression);
  return (
    expression && answer && { place: isFunction(node) ? expression : node, expression, answer }
  );
}

function isOnPurpose({ weight }: Answer, met: Met): boolean {
  if (weight === 'refusal' || met.answersAgain) {
    return false;
  }
  return weight === 'success' || met.keepsAnAnswerAway;
}

function isMeantForOthers({ file, answer, branch, met, scope }: Run): boolean {
  if (
    met.works.size === 0 ||
    isOnPurpose(answer, met) ||
    scope.type !== AST_NODE_TYPES.BlockStatement
  ) {
    return false;
  }
  if (!met.answersAgain && isOptional(file, { branch, answer }, met.works)) {
    return false;
  }
  const all = newRun(file, answer, branch);
  all.isBegunEnough = !met.answersAgain;
  runList(all, scope.body, [START]);
  return stepsOf(all) < MOST_STEPS && [...met.works].some((statement) => all.open.has(statement));
}

function withResult(file: File, target: TSESTree.Node, { state, value }: Exit): State {
  const kept = forget(state, new Set([shownText(file, target)]));
  if (value === undefined || isNullish(bare(value))) {
    return { ...kept, missing: new Set([...kept.missing, shownText(file, target)]) };
  }
  return answerOf(file, value)?.channel === 'response' ? learn(kept, heldFact(file, target)) : kept;
}

function afterCallback(file: File, branch: Branch, exits: readonly Exit[]): readonly State[] {
  const target = awaitedTarget(branch);
  return settled(
    exits.map((exit) => (target === undefined ? exit.state : withResult(file, target, exit))),
  );
}

function outerFallsThrough(run: Run, exits: readonly Exit[]): Kind | undefined {
  climb(run, run.branch.node, afterCallback(run.file, run.branch, exits));
  return isMeantForOthers(run) ? 'callback' : undefined;
}

export function fallsThrough(
  file: File,
  branch: Branch,
  { place, expression, answer }: Candidate,
): Kind | undefined {
  const outer = awaitedCatch(enclosingFunction(place));
  const start = outer && arrive(newRun(file, answer, outer), outer.node, [START]).slice(0, 1);
  const run = newRun(file, answer, branch);
  if (stepsOf(run) > MOST_STEPS) {
    return undefined;
  }
  const states = arrive(run, place, start ?? [START]).map((state): State => ({
    ...state,
    stage: 'answered',
  }));
  const exits =
    place.type === AST_NODE_TYPES.ExpressionStatement
      ? climb(run, place, states)
      : states.map((state) => ({ state, value: expression }));
  if (branch.kind !== 'callback' && isMeantForOthers(run)) {
    return branch.kind;
  }
  return outer && outerFallsThrough(newRun(file, answer, outer), exits);
}

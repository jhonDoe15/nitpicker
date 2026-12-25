import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { Context } from '../../security/security-values.mts';
import { identifierName } from '../../typed/node-views.mts';
import { ancestorsOf, contains } from '../../analysis/ancestry/ancestry.mts';
import { calleeName, isFunction } from '../../typed/syntax-views.mts';
import { chainArguments, inputsSoFar, type Call } from '../builders/chain-execution.mts';
import { isArithmeticSelfUpdate, isCounterStep, resultNames } from '../paging-calls.mts';
import { isConsumingCall, isReference, namesIn, patternNames } from '../repeats/loop-names.mts';
import { assignedBindings, declaredBindings, takesPicked } from '../repeats/picked-items.mts';
import {
  descendants,
  enclosingLoop,
  exitsLoop,
  isIdentifierAssignment,
  isLoop,
  isTestedLoop,
  type LoopNode,
  type TestedLoop,
  type VisitorKeys,
} from '../shapes/loop-shapes.mts';
import {
  NOTHING,
  type Attempt,
  FAILURE,
  outcomeOf,
  readsError,
  readsOf,
  SUCCESS,
} from './attempt-outcomes.mts';
import { passNodes } from '../bounded/pass-changes.mts';

type Pass = {
  readonly loop: TestedLoop;
  readonly nodes: readonly TSESTree.Node[];
  readonly visitorKeys: VisitorKeys;
};

const SIZES = new Set(['length', 'size']);
const WORK = new Set<string>([AST_NODE_TYPES.CallExpression, AST_NODE_TYPES.NewExpression]);

function steppedName(node: TSESTree.Node): string | undefined {
  if (node.type === AST_NODE_TYPES.UpdateExpression) {
    return identifierName(node.argument);
  }
  return isIdentifierAssignment(node) && isArithmeticSelfUpdate(node) && isCounterStep(node)
    ? node.left.name
    : undefined;
}

function limitedCounters({ loop, nodes, visitorKeys }: Pass): ReadonlySet<string> {
  const test = loop.test === null ? [] : descendants(loop.test, visitorKeys, isFunction);
  if (test.some((node) => SIZES.has(calleeName(node)))) {
    return new Set();
  }
  const stepped = new Set([...nodes, ...test].map(steppedName));
  return new Set(
    test
      .filter(isReference)
      .map(({ name }) => name)
      .filter((name) => stepped.has(name)),
  );
}

function inputsOf(call: Call): readonly TSESTree.Node[] {
  const client = call.type === AST_NODE_TYPES.CallExpression ? call.callee : call.tag;
  return [client, ...chainArguments(call), ...inputsSoFar(call)];
}

function picksNext(node: TSESTree.Node): boolean {
  const indexed =
    node.type === AST_NODE_TYPES.MemberExpression &&
    node.computed &&
    node.property.type !== AST_NODE_TYPES.Literal;
  return indexed || isConsumingCall(node);
}

function takesAnother(call: Call, counters: ReadonlySet<string>, pass: Pass): boolean {
  const { nodes, visitorKeys } = pass;
  return takesPicked(inputsOf(call), [...declaredBindings(nodes), ...assignedBindings(nodes)], {
    picks: (node) => picksNext(node) || (isReference(node) && counters.has(node.name)),
    visitorKeys,
  });
}

function takesNewValue(call: Call, { nodes, visitorKeys }: Pass): boolean {
  const read = new Set(inputsOf(call).flatMap((input) => [...namesIn(input, visitorKeys)]));
  return declaredBindings(nodes)
    .filter(({ target }) => patternNames(target).some((name) => read.has(name)))
    .some(({ value }) => {
      const kinds = new Set<string>(
        descendants(value, visitorKeys, isFunction).map(({ type }) => type),
      );
      return (
        !kinds.has(AST_NODE_TYPES.AwaitExpression) && [...WORK].some((kind) => kinds.has(kind))
      );
    });
}

function isOwnStatement(node: TSESTree.Node, { loop }: Pass): boolean {
  return ancestorsOf(node).find(isLoop) === loop;
}

function ownBranches(pass: Pass): readonly TSESTree.IfStatement[] {
  return pass.nodes
    .filter((node) => node.type === AST_NODE_TYPES.IfStatement)
    .filter((node) => isOwnStatement(node, pass));
}

function isReplaced(read: TSESTree.Node): boolean {
  const { parent } = read;
  return (
    parent?.type === AST_NODE_TYPES.AssignmentExpression &&
    parent.operator === '=' &&
    parent.left === read
  );
}

function isJudged(read: TSESTree.Node, { loop }: Pass): boolean {
  return ancestorsOf(read)
    .filter((ancestor) => contains(loop.body, ancestor))
    .some(
      (ancestor) =>
        ancestor.type === AST_NODE_TYPES.ThrowStatement ||
        ancestor.type === AST_NODE_TYPES.VariableDeclarator ||
        (ancestor.type === AST_NODE_TYPES.IfStatement && contains(ancestor.test, read)),
    );
}

function isOnlyKeptBy(branch: TSESTree.Node, attempt: Attempt, pass: Pass): boolean {
  return readsOf(pass.nodes, attempt).every(
    (read) =>
      read === attempt.call ||
      contains(branch, read) ||
      ancestorsOf(read)
        .slice(0, 1)
        .some((parent) => contains(parent, attempt.call)) ||
      isReplaced(read) ||
      readsError(read) ||
      isJudged(read, pass),
  );
}

function leavesOnSuccess(attempt: Attempt & { readonly call: Call }, pass: Pass): boolean {
  const { visitorKeys } = pass;
  const wanted = new Set(takesNewValue(attempt.call, pass) ? [SUCCESS, NOTHING] : [SUCCESS]);
  return ownBranches(pass).some(({ test, consequent, alternate }) => {
    const outcome = outcomeOf(test, attempt, visitorKeys);
    const leaving = outcome === FAILURE ? alternate : consequent;
    return (
      leaving !== null &&
      (outcome === FAILURE || wanted.has(outcome ?? '')) &&
      exitsLoop(leaving, visitorKeys) &&
      isOnlyKeptBy(leaving, attempt, pass)
    );
  });
}

function lastStatement({ body }: TestedLoop): TSESTree.Statement | undefined {
  return body.type === AST_NODE_TYPES.BlockStatement ? body.body.at(-1) : undefined;
}

function repeatsOn(attempt: Attempt, kept: boolean, pass: Pass): boolean {
  const wanted = new Set(kept ? [FAILURE, NOTHING, SUCCESS] : [FAILURE, NOTHING]);
  const repeats = pass.nodes
    .filter((node) => node.type === AST_NODE_TYPES.ContinueStatement)
    .filter((node) => isOwnStatement(node, pass));
  return (
    repeats.length > 0 &&
    repeats.every((repeat) =>
      ownBranches(pass).some(
        ({ test, consequent }) =>
          contains(consequent, repeat) &&
          wanted.has(outcomeOf(test, attempt, pass.visitorKeys) ?? ''),
      ),
    )
  );
}

function endsUnlessFailed(attempt: Attempt & { readonly call: Call }, pass: Pass): boolean {
  const last = lastStatement(pass.loop);
  return (
    (last?.type === AST_NODE_TYPES.ReturnStatement ||
      last?.type === AST_NODE_TYPES.BreakStatement) &&
    repeatsOn(attempt, takesNewValue(attempt.call, pass) && isOnlyKeptBy(last, attempt, pass), pass)
  );
}

export function isRepeatedAttempt(
  call: Call,
  loop: LoopNode | undefined,
  context: Context,
): boolean {
  if (!isTestedLoop(loop) || enclosingLoop(loop, context) !== undefined) {
    return false;
  }
  const { visitorKeys } = context.sourceCode;
  const pass = { loop, nodes: passNodes({ loop, child: loop.body }, visitorKeys), visitorKeys };
  const counters = limitedCounters(pass);
  if (counters.size === 0 || takesAnother(call, counters, pass)) {
    return false;
  }
  const attempt = { call, names: resultNames(call, pass.nodes, visitorKeys) };
  return endsUnlessFailed(attempt, pass) || leavesOnSuccess(attempt, pass);
}

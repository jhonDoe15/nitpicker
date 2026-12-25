import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { wordsOf as untypedWordsOf } from '../../../../../../../shared/naming/secret-words.mts';
import type { Context } from '../../security/security-values.mts';
import { depthFirst } from '../../typed/node-views.mts';
import { calleeName, TYPE_WRAPPERS, unwrapOf } from '../../typed/syntax-views.mts';
import { chainStart, inputsSoFar, outerCalls, type Call } from '../builders/chain-execution.mts';
import { isConsumingCall } from '../repeats/loop-names.mts';
import { intoFunctions } from '../repeats/polling-loops.mts';
import {
  descendants,
  isTestedLoop,
  type LoopNode,
  type TestedLoop,
} from '../shapes/loop-shapes.mts';
import { isOpenLoop } from '../paging-calls.mts';
import { endsByLeaving } from '../../support/flow/guard-forms.mts';
import { readsChanging, unsteadyNames } from './steady-names.mts';

const wordsOf: (name: string) => string[] = untypedWordsOf;

const STOPS = new Set([
  'abort',
  'aborted',
  'aborting',
  'stop',
  'stopped',
  'stopping',
  'cancel',
  'cancelled',
  'canceled',
  'close',
  'closed',
  'closing',
  'shutdown',
  'shutting',
  'shut',
  'terminate',
  'terminated',
  'terminating',
  'destroyed',
  'disposed',
  'exit',
  'exiting',
  'quit',
  'running',
  'run',
  'active',
  'alive',
  'started',
]);
const STOP_SUFFIXES = new Set(['requested', 'down', 'signaled', 'signalled']);
const EQUALITY = new Set(['===', '!==', '==', '!=']);
const TAKING_VERBS = new Set<string | undefined>([
  'next',
  'take',
  'pop',
  'shift',
  'dequeue',
  'poll',
]);

function isStopName(name: string): boolean {
  const words = wordsOf(name);
  const last = words.at(-1) ?? '';
  return STOPS.has(last) || (STOP_SUFFIXES.has(last) && words.some((word) => STOPS.has(word)));
}

function testedParts(test: TSESTree.Node): readonly TSESTree.Node[] {
  const plain = unwrapOf(test, TYPE_WRAPPERS);
  if (plain.type === AST_NODE_TYPES.LogicalExpression) {
    return [plain.left, plain.right];
  }
  if (plain.type === AST_NODE_TYPES.UnaryExpression && plain.operator === '!') {
    return [plain.argument];
  }
  const compared =
    plain.type === AST_NODE_TYPES.BinaryExpression &&
    EQUALITY.has(plain.operator) &&
    plain.right.type === AST_NODE_TYPES.Literal &&
    typeof plain.right.value === 'boolean';
  return compared ? [plain.left] : [];
}

function isStopFlag(test: TSESTree.Node): boolean {
  const plain = unwrapOf(test, TYPE_WRAPPERS);
  const asked =
    plain.type === AST_NODE_TYPES.CallExpression && plain.arguments.length === 0
      ? plain.callee
      : plain;
  return isStopName(calleeName(asked));
}

function testsOnlyStopFlags(test: TSESTree.Node): boolean {
  return [...depthFirst(test, testedParts)]
    .filter((part) => testedParts(part).length === 0)
    .every(isStopFlag);
}

function takesNext(node: TSESTree.Node): boolean {
  return (
    isConsumingCall(node) ||
    (node.type === AST_NODE_TYPES.CallExpression &&
      TAKING_VERBS.has(wordsOf(calleeName(node.callee)).at(0)))
  );
}

function takesSomethingNew(call: Call, loop: LoopNode, context: Context): boolean {
  const { visitorKeys } = context.sourceCode;
  const changing = unsteadyNames(loop, context);
  const inputs = [chainStart(call), ...inputsSoFar(call), ...outerCalls(call).flatMap(inputsSoFar)];
  return inputs
    .flatMap((input) => descendants(input, visitorKeys, intoFunctions))
    .some(
      (node) =>
        takesNext(node) ||
        node.type === AST_NODE_TYPES.UpdateExpression ||
        readsChanging(node, changing),
    );
}

function endsLoop(statement: TSESTree.Statement): boolean {
  const skips =
    statement.type === AST_NODE_TYPES.ContinueStatement ||
    (statement.type === AST_NODE_TYPES.BlockStatement &&
      statement.body.at(-1)?.type === AST_NODE_TYPES.ContinueStatement);
  return !skips && endsByLeaving(statement);
}

function stopsFromBody({ body }: TestedLoop): boolean {
  return (
    body.type === AST_NODE_TYPES.BlockStatement &&
    body.body.some(
      (statement) =>
        statement.type === AST_NODE_TYPES.IfStatement &&
        statement.alternate === null &&
        endsLoop(statement.consequent) &&
        testsOnlyStopFlags(statement.test),
    )
  );
}

function endsOnStop(loop: TestedLoop): boolean {
  if (isOpenLoop(loop)) {
    return stopsFromBody(loop);
  }
  return loop.test !== null && testsOnlyStopFlags(loop.test);
}

export function isWorkerCall(call: Call, loop: LoopNode | undefined, context: Context): boolean {
  return isTestedLoop(loop) && endsOnStop(loop) && !takesSomethingNew(call, loop, context);
}

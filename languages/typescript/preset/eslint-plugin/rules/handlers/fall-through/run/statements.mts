import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isLoop, type Loop } from '../../../decided/statement-flow.mts';
import { shownText, writtenIn } from '../file-view.mts';
import { caseEntries, intoCaught } from './assume.mts';
import {
  afterLabel,
  caughtJumps,
  flowTo,
  joined,
  jumpFlow,
  NOWHERE,
  statesOf,
  withoutJumps,
  type Flow,
} from './flow.mts';
import {
  declare,
  evaluate,
  evaluateTest,
  forgetAll,
  returned,
  runExpression,
  split,
  stepsOf,
  takeBack,
  type Run,
} from './run.mts';
import { hasNoRounds } from '../work/empty.mts';
import { settled, type State } from './state.mts';

type States = readonly State[];

function runArm(run: Run, arm: TSESTree.Node | undefined, states: States): Flow {
  return arm === undefined || states.length === 0 ? flowTo(states) : runStatement(run, arm, states);
}

function either(first: Flow, second: Flow): Flow {
  return { ...joined(first, second), next: settled([...first.next, ...second.next]) };
}

function runIf(run: Run, statement: TSESTree.IfStatement, before: States): Flow {
  const { test, consequent, alternate } = statement;
  const tested = evaluateTest(run, { statement, expression: test }, before);
  const states = run.branch.node === statement ? takeBack(tested) : tested;
  const { held, failed } = split(run, { statement, test }, states);
  return either(runArm(run, consequent, held), runArm(run, alternate ?? undefined, failed));
}

function quietly(run: Run, arm: TSESTree.Node | undefined, states: States): Flow {
  run.quiet += 1;
  const flow = runArm(run, arm, states);
  run.quiet -= 1;
  return flow;
}

export function runFinally(run: Run, statement: TSESTree.TryStatement, flow: Flow): Flow {
  return statement.finalizer === null
    ? flow
    : joined(flow, quietly(run, statement.finalizer, flow.next));
}

function runTry(run: Run, statement: TSESTree.TryStatement, states: States): Flow {
  const { block, handler } = statement;
  const tried = runArm(run, block, states);
  const caught =
    handler === null
      ? NOWHERE
      : quietly(run, handler.body, intoCaught(run.file, statement, states));
  return runFinally(run, statement, either(tried, caught));
}

function neverEnds(run: Run, loop: Loop): boolean {
  if (loop.type === AST_NODE_TYPES.ForInStatement || loop.type === AST_NODE_TYPES.ForOfStatement) {
    return false;
  }
  return (
    loop.test === null ||
    (loop.type !== AST_NODE_TYPES.ForStatement && shownText(run.file, loop.test) === 'true')
  );
}

export function afterLoop(run: Run, loop: Loop, flow: Flow): Flow {
  const breaks = caughtJumps(loop, flow, true);
  const rounds = caughtJumps(loop, flow, false);
  const ended = neverEnds(run, loop)
    ? []
    : forgetAll([...flow.next, ...statesOf(rounds)], writtenIn(run.file, loop));
  const next = settled([...ended, ...statesOf(breaks)]);
  return { ...withoutJumps(flow, [...breaks, ...rounds]), next };
}

function startLoop(run: Run, statement: Loop, states: States): States {
  if (statement.type === AST_NODE_TYPES.ForStatement) {
    const { init } = statement;
    if (init === null) {
      return states;
    }
    return init.type === AST_NODE_TYPES.VariableDeclaration
      ? declare(run, init, states)
      : evaluate(run, { statement, expression: init }, states);
  }
  return 'right' in statement
    ? evaluate(run, { statement, expression: statement.right }, states)
    : states;
}

function runLoop(run: Run, statement: Loop, before: States): Flow {
  const written = writtenIn(run.file, statement);
  const started = Map.groupBy(startLoop(run, statement, before), (state) =>
    hasNoRounds(run.file, statement, state),
  );
  const idle = started.get(true) ?? [];
  const states = forgetAll(started.get(false) ?? [], written);
  const isLate = statement.type === AST_NODE_TYPES.DoWhileStatement;
  const test = 'test' in statement && !isLate ? (statement.test ?? undefined) : undefined;
  const { held, failed } =
    test === undefined
      ? { held: states, failed: isLate ? [] : states }
      : split(run, { statement, test }, states);
  const flow = runArm(run, statement.body, held);
  return afterLoop(run, statement, { ...flow, next: [...flow.next, ...failed, ...idle] });
}

export function afterSwitch(statement: TSESTree.SwitchStatement, flow: Flow): Flow {
  const breaks = caughtJumps(statement, flow, true);
  return { ...withoutJumps(flow, breaks), next: settled([...flow.next, ...statesOf(breaks)]) };
}

function runSwitch(run: Run, statement: TSESTree.SwitchStatement, before: States): Flow {
  const states = evaluateTest(run, { statement, expression: statement.discriminant }, before);
  const { entries, left } = caseEntries(run.file, statement, states);
  let flow = NOWHERE;
  for (const { switchCase, states: entered } of entries) {
    const reached = settled([...flow.next, ...entered]);
    flow = joined(flow, runList(run, switchCase.consequent, reached));
  }
  return afterSwitch(statement, { ...flow, next: [...flow.next, ...left] });
}

function runLeaving(run: Run, statement: TSESTree.Node, states: States): Flow {
  if (statement.type === AST_NODE_TYPES.ReturnStatement) {
    const exits = returned(run, statement, states);
    return {
      ...NOWHERE,
      exits: exits.map((state) => ({ state, value: statement.argument ?? undefined })),
    };
  }
  if (
    statement.type === AST_NODE_TYPES.BreakStatement ||
    statement.type === AST_NODE_TYPES.ContinueStatement
  ) {
    return jumpFlow(statement, states);
  }
  return statement.type === AST_NODE_TYPES.ThrowStatement ? NOWHERE : flowTo(states);
}

function runNested(run: Run, statement: TSESTree.Node, states: States): Flow {
  if (statement.type === AST_NODE_TYPES.TryStatement) {
    return runTry(run, statement, states);
  }
  if (statement.type === AST_NODE_TYPES.SwitchStatement) {
    return runSwitch(run, statement, states);
  }
  if (statement.type === AST_NODE_TYPES.LabeledStatement) {
    return afterLabel(statement, runStatement(run, statement.body, states));
  }
  return isLoop(statement) ? runLoop(run, statement, states) : runLeaving(run, statement, states);
}

function runKnown(run: Run, statement: TSESTree.Node, states: States): Flow {
  if (statement.type === AST_NODE_TYPES.ExpressionStatement) {
    return flowTo(runExpression(run, statement, states));
  }
  if (statement.type === AST_NODE_TYPES.VariableDeclaration) {
    return flowTo(declare(run, statement, states));
  }
  if (statement.type === AST_NODE_TYPES.BlockStatement) {
    return runList(run, statement.body, states);
  }
  return statement.type === AST_NODE_TYPES.IfStatement
    ? runIf(run, statement, states)
    : runNested(run, statement, states);
}

function runStatement(run: Run, statement: TSESTree.Node, states: States): Flow {
  const isBranch = run.branch.node === statement && run.branch.kind !== 'if';
  if (isBranch || states.some(({ stage }) => stage === 'open')) {
    run.open.add(statement);
  }
  run.file.steps.set(run.scope, stepsOf(run) + states.length);
  return runKnown(run, statement, isBranch ? takeBack(states) : states);
}

export function runList(run: Run, statements: readonly TSESTree.Node[], states: States): Flow {
  let flow = flowTo(states);
  for (const statement of statements) {
    if (flow.next.length === 0) {
      break;
    }
    flow = joined(flow, runStatement(run, statement, flow.next));
  }
  return flow;
}

import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { syntaxChildren } from '../../../decided/syntax.mts';
import { isCall, isFunction, type CallLike } from '../../../typed/syntax-views.mts';
import { handsOn, isAnyAnswer } from '../answers/answers.mts';
import { guardedCall } from '../answers/continuation.mts';
import { breaksOff, settlesDeferred } from '../answers/response.mts';
import { namedMember, type File, type Stage } from '../file-view.mts';

type Stages = readonly Stage[];
const ANSWERED: Stage = 'answered';

function unique(stages: Stages): Stages {
  return [...new Set(stages)];
}

function argumentsWithoutFailure(call: CallLike): readonly TSESTree.Node[] {
  const method = namedMember(call.callee);
  if (method === 'catch') {
    return [];
  }
  return method === 'then' ? call.arguments.slice(0, 1) : call.arguments;
}

function throughCall(file: File, call: CallLike, below: Stages): Stages {
  if (isAnyAnswer(file, call) || breaksOff(file, call) || settlesDeferred(call)) {
    return [ANSWERED];
  }
  const hands = argumentsWithoutFailure(call).some((argument) => handsOn(file, argument));
  return hands ? unique(below.map((stage) => (stage === 'open' ? 'handed' : stage))) : below;
}

function through(file: File, node: TSESTree.Node, stages: Stages): Stages {
  if (isFunction(node)) {
    return stages;
  }
  const guarded = guardedCall(node);
  if (guarded !== undefined && isAnyAnswer(file, guarded)) {
    return [ANSWERED];
  }
  if (node.type === AST_NODE_TYPES.LogicalExpression) {
    const left = through(file, node.left, stages);
    return unique([...left, ...through(file, node.right, left)]);
  }
  if (node.type === AST_NODE_TYPES.ConditionalExpression) {
    const tested = through(file, node.test, stages);
    const arms = [node.consequent, node.alternate];
    return unique(arms.flatMap((arm) => through(file, arm, tested)));
  }
  const below = syntaxChildren(node).reduce(
    (reached, child) => through(file, child, reached),
    stages,
  );
  return isCall(node) ? throughCall(file, node, below) : below;
}

export function stagesAfter(file: File, expression: TSESTree.Node, stage: Stage): Stages {
  if (stage === ANSWERED) {
    return [stage];
  }
  const known = file.stages.get(expression) ?? new Map<Stage, Stages>();
  file.stages.set(expression, known);
  const reached = known.get(stage) ?? through(file, expression, [stage]);
  known.set(stage, reached);
  return reached;
}

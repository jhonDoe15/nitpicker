import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { Context } from '../../security/security-values.mts';
import { ancestorsOf, contains, type SourceCode } from '../../typed/node-views.mts';
import { isFunction } from '../../typed/syntax-views.mts';
import { cachedValue } from '../../../../../../../shared/values/caching/cached-value.mts';
import { descendants, enclosingLoop, isLoop } from './loop-shapes.mts';

type Jump = TSESTree.BreakStatement | TSESTree.ContinueStatement;
type Exit = 'function' | Jump;
type Leap = { readonly jump: Jump; readonly target: TSESTree.Node | undefined };

const leaps = new WeakMap<SourceCode, readonly Leap[]>();

function isJump(node: TSESTree.Node): node is Jump {
  return (
    node.type === AST_NODE_TYPES.BreakStatement || node.type === AST_NODE_TYPES.ContinueStatement
  );
}

function isTargetOf(jump: Jump, node: TSESTree.Node): boolean {
  if (jump.label !== null) {
    return node.type === AST_NODE_TYPES.LabeledStatement && node.label.name === jump.label.name;
  }
  const leavesSwitch = jump.type === AST_NODE_TYPES.BreakStatement;
  return isLoop(node) || (leavesSwitch && node.type === AST_NODE_TYPES.SwitchStatement);
}

function jumpTarget(jump: Jump): TSESTree.Node | undefined {
  return ancestorsOf(jump).find((ancestor) => isTargetOf(jump, ancestor));
}

function jumpsIn(sourceCode: SourceCode): readonly Leap[] {
  return cachedValue(leaps, sourceCode, () =>
    descendants(sourceCode.ast, sourceCode.visitorKeys, () => false)
      .filter(isJump)
      .map((jump) => ({ jump, target: jumpTarget(jump) })),
  );
}

function jumpsOutOf(statement: TSESTree.Node, sourceCode: SourceCode): boolean {
  return jumpsIn(sourceCode).some(
    ({ jump, target }) =>
      contains(statement, jump) && target !== undefined && !contains(statement, target),
  );
}

function endsFunction(statement: TSESTree.Node | null, sourceCode: SourceCode): boolean {
  switch (statement?.type) {
    case AST_NODE_TYPES.ReturnStatement:
    case AST_NODE_TYPES.ThrowStatement: {
      return true;
    }
    case AST_NODE_TYPES.BlockStatement: {
      return exitAmong(statement.body, sourceCode) === 'function';
    }
    case AST_NODE_TYPES.IfStatement: {
      const branches = [statement.consequent, statement.alternate];
      return branches.every((branch) => endsFunction(branch, sourceCode));
    }
    default: {
      return false;
    }
  }
}

function exitAmong(statements: readonly TSESTree.Node[], sourceCode: SourceCode): Exit | undefined {
  for (const statement of statements) {
    if (endsFunction(statement, sourceCode)) {
      return 'function';
    }
    if (isJump(statement) || jumpsOutOf(statement, sourceCode)) {
      return isJump(statement) ? statement : undefined;
    }
  }
  return undefined;
}

function siblingsOf(node: TSESTree.Node): readonly TSESTree.Node[] {
  const { parent } = node;
  if (parent?.type === AST_NODE_TYPES.BlockStatement) {
    return parent.body;
  }
  return parent?.type === AST_NODE_TYPES.SwitchCase && parent.test !== node
    ? parent.consequent
    : [node];
}

function exitAfter(
  node: TSESTree.Node,
  loop: TSESTree.Node,
  sourceCode: SourceCode,
): Exit | undefined {
  const steps = [node, ...ancestorsOf(node)];
  for (const step of steps.slice(0, steps.indexOf(loop))) {
    const siblings = siblingsOf(step);
    const exit = exitAmong(siblings.slice(siblings.indexOf(step)), sourceCode);
    if (exit !== undefined) {
      return exit;
    }
  }
  return undefined;
}

function isCaughtInLoop(node: TSESTree.Node, { sourceCode }: Context): boolean {
  const ancestors = ancestorsOf(node);
  const boundary = ancestors.findIndex((ancestor) => isFunction(ancestor));
  const inside = boundary === -1 ? ancestors : ancestors.slice(0, boundary);
  const caught = inside.findIndex(
    (ancestor) =>
      ancestor.type === AST_NODE_TYPES.TryStatement &&
      ancestor.handler !== null &&
      contains(ancestor.block, node) &&
      !endsFunction(ancestor.handler.body, sourceCode),
  );
  return caught !== -1 && inside.slice(caught).some((ancestor) => isLoop(ancestor));
}

function runsOnce(node: TSESTree.Node, context: Context): boolean {
  if (enclosingLoop(node, context) !== undefined) {
    return false;
  }
  const around = ancestorsOf(node).find((ancestor) => isFunction(ancestor));
  return around === undefined || runsOnce(around, context);
}

function outermostLoop(loop: TSESTree.Node, context: Context): TSESTree.Node {
  const outer = enclosingLoop(loop, context)?.loop;
  return outer === undefined ? loop : outermostLoop(outer, context);
}

function leaves(node: TSESTree.Node, context: Context): boolean {
  const loop = enclosingLoop(node, context)?.loop;
  if (loop === undefined) {
    return runsOnce(node, context);
  }
  const exit = exitAfter(node, loop, context.sourceCode);
  if (exit === 'function') {
    return runsOnce(outermostLoop(loop, context), context);
  }
  const target = exit?.type === AST_NODE_TYPES.BreakStatement ? jumpTarget(exit) : undefined;
  return target !== undefined && leaves(target, context);
}

export function leavesItsLoops(node: TSESTree.Node, context: Context): boolean {
  return !isCaughtInLoop(node, context) && leaves(node, context);
}

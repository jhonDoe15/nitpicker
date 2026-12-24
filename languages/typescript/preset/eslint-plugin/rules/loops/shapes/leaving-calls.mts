import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { Context } from '../../security/security-values.mts';
import { ancestorsOf, contains, type SourceCode } from '../../typed/node-views.mts';
import { isFunction } from '../../typed/syntax-views.mts';
import { cachedValue } from '../../../../../../../shared/values/caching/cached-value.mts';
import { appendAll } from '../../../../../../../shared/lists/lists.mts';
import { descendants, enclosingLoop, isLoop } from './loop-shapes.mts';

type Jump = TSESTree.BreakStatement | TSESTree.ContinueStatement;
type Exit = typeof LEAVES_FUNCTION | Jump;
type Leap = { readonly jump: Jump; readonly target: TSESTree.Node | undefined };
type Nested = { readonly ending: ReadonlySet<TSESTree.Node>; readonly sourceCode: SourceCode };

const LEAVES_FUNCTION = 'function';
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

function partsOf(statement: TSESTree.Node): readonly TSESTree.Node[] {
  if (statement.type === AST_NODE_TYPES.BlockStatement) {
    return statement.body;
  }
  return statement.type === AST_NODE_TYPES.IfStatement && statement.alternate !== null
    ? [statement.consequent, statement.alternate]
    : [];
}

function firstExit(
  statements: readonly TSESTree.Node[],
  { ending, sourceCode }: Nested,
): Exit | undefined {
  for (const statement of statements) {
    if (ending.has(statement)) {
      return LEAVES_FUNCTION;
    }
    if (isJump(statement) || jumpsOutOf(statement, sourceCode)) {
      return isJump(statement) ? statement : undefined;
    }
  }
  return undefined;
}

function endsFunction(statement: TSESTree.Node, nested: Nested): boolean {
  if (statement.type === AST_NODE_TYPES.IfStatement) {
    const branches = partsOf(statement);
    return branches.length > 0 && branches.every((branch) => nested.ending.has(branch));
  }
  return (
    statement.type === AST_NODE_TYPES.ReturnStatement ||
    statement.type === AST_NODE_TYPES.ThrowStatement ||
    firstExit(partsOf(statement), nested) === LEAVES_FUNCTION
  );
}

function exitAmong(statements: readonly TSESTree.Node[], sourceCode: SourceCode): Exit | undefined {
  const outerFirst = [...statements];
  for (const statement of outerFirst) {
    appendAll(outerFirst, partsOf(statement));
  }
  const ending = new Set<TSESTree.Node>();
  for (const statement of outerFirst.toReversed()) {
    if (endsFunction(statement, { ending, sourceCode })) {
      ending.add(statement);
    }
  }
  return firstExit(statements, { ending, sourceCode });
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
      exitAmong([ancestor.handler.body], sourceCode) !== LEAVES_FUNCTION,
  );
  return caught !== -1 && inside.slice(caught).some((ancestor) => isLoop(ancestor));
}

function runsOnce(node: TSESTree.Node, context: Context): boolean {
  const functions = ancestorsOf(node).filter((ancestor) => isFunction(ancestor));
  return [node, ...functions].every((part) => enclosingLoop(part, context) === undefined);
}

function outermostLoop(loop: TSESTree.Node, context: Context): TSESTree.Node {
  const loops = [loop];
  for (const inner of loops) {
    const outer = enclosingLoop(inner, context)?.loop;
    if (outer !== undefined) {
      loops.push(outer);
    }
  }
  return loops.at(-1) ?? loop;
}

function leaves(node: TSESTree.Node, context: Context): boolean {
  const places = [node];
  for (const place of places) {
    const loop = enclosingLoop(place, context)?.loop;
    if (loop === undefined) {
      return runsOnce(place, context);
    }
    const exit = exitAfter(place, loop, context.sourceCode);
    if (exit === LEAVES_FUNCTION) {
      return runsOnce(outermostLoop(loop, context), context);
    }
    const target = exit?.type === AST_NODE_TYPES.BreakStatement ? jumpTarget(exit) : undefined;
    if (target !== undefined) {
      places.push(target);
    }
  }
  return false;
}

export function leavesItsLoops(node: TSESTree.Node, context: Context): boolean {
  return !isCaughtInLoop(node, context) && leaves(node, context);
}

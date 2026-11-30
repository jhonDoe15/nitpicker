import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { startsRepeatedly } from '../child-heaps/repeated-starts.mts';
import { ancestorsOf, depthFirst, nameOf, nodeChildren } from '../typed/node-views.mts';
import { isFunction } from '../typed/syntax-views.mts';

const HANDLE_CLASSES = new Set(['Solver', 'Optimize', 'Fixedpoint']);
const RELEASERS = new Set(['release', 'delete']);
const LISTENER_METHODS = /^(?:on|once|addListener|prependListener|addEventListener)$/u;
const HANDLER_PROPERTY = /^on[a-z]+$/u;

type Handle = {
  readonly declarator: TSESTree.VariableDeclarator;
  readonly references: readonly TSESLint.Scope.Reference[];
};

function propertyName(node: TSESTree.MemberExpression): string | undefined {
  return node.computed ? undefined : nameOf(node.property);
}

function handleDeclarator(node: TSESTree.NewExpression): TSESTree.VariableDeclarator | undefined {
  const { callee, parent } = node;
  const created =
    callee.type === AST_NODE_TYPES.MemberExpression &&
    HANDLE_CLASSES.has(propertyName(callee) ?? '');
  return created &&
    parent.type === AST_NODE_TYPES.VariableDeclarator &&
    parent.id.type === AST_NODE_TYPES.Identifier
    ? parent
    : undefined;
}

function memberUse(reference: TSESLint.Scope.Reference): TSESTree.MemberExpression | undefined {
  const { parent } = reference.identifier;
  return parent.type === AST_NODE_TYPES.MemberExpression && parent.object === reference.identifier
    ? parent
    : undefined;
}

// A local that is only used through its own members cannot outlive the function.
function escapes(handle: Handle): boolean {
  return handle.references.some(
    (reference) =>
      reference.identifier !== handle.declarator.id && memberUse(reference) === undefined,
  );
}

function releaseCalls(handle: Handle): TSESTree.CallExpression[] {
  return handle.references.flatMap((reference) => {
    const member = memberUse(reference);
    const call = member?.parent;
    return member !== undefined &&
      RELEASERS.has(propertyName(member) ?? '') &&
      call?.type === AST_NODE_TYPES.CallExpression &&
      call.callee === member
      ? [call]
      : [];
  });
}

function inFinalizer(call: TSESTree.Node, declarator: TSESTree.VariableDeclarator): boolean {
  const chain = [call, ...ancestorsOf(call)];
  return chain.some(
    (node) =>
      node.parent?.type === AST_NODE_TYPES.TryStatement &&
      node.parent.finalizer === node &&
      node.parent.range[0] > declarator.range[1],
  );
}

function statementsOf(node: TSESTree.Node): readonly TSESTree.Node[] | undefined {
  if (node.type === AST_NODE_TYPES.BlockStatement || node.type === AST_NODE_TYPES.Program) {
    return node.body;
  }
  return node.type === AST_NODE_TYPES.SwitchCase ? node.consequent : undefined;
}

function isReleaseStatement(statement: TSESTree.Node, calls: ReadonlySet<TSESTree.Node>): boolean {
  if (statement.type !== AST_NODE_TYPES.ExpressionStatement) {
    return false;
  }
  const { expression } = statement;
  return calls.has(
    expression.type === AST_NODE_TYPES.AwaitExpression ? expression.argument : expression,
  );
}

function releasedBefore(
  from: TSESTree.Node,
  calls: ReadonlySet<TSESTree.Node>,
  declarator: TSESTree.VariableDeclarator,
): boolean {
  let child = from;
  for (const ancestor of ancestorsOf(from)) {
    const statements = statementsOf(ancestor);
    const index = statements?.indexOf(child) ?? -1;
    if (
      statements
        ?.slice(0, Math.max(index, 0))
        .some(
          (statement) =>
            statement.range[0] > declarator.range[1] && isReleaseStatement(statement, calls),
        )
    ) {
      return true;
    }
    if (isFunction(ancestor)) {
      return false;
    }
    child = ancestor;
  }
  return false;
}

function returnsOf(fn: TSESTree.Node): TSESTree.ReturnStatement[] {
  return [...depthFirst<TSESTree.Node>(fn, nodeChildren)].filter(
    (node): node is TSESTree.ReturnStatement =>
      node.type === AST_NODE_TYPES.ReturnStatement &&
      ancestorsOf(node).find((ancestor) => isFunction(ancestor)) === fn,
  );
}

function insideRange(inner: TSESTree.Node, outer: TSESTree.Node): boolean {
  return outer.range[0] <= inner.range[0] && inner.range[1] <= outer.range[1];
}

// The statements that follow the declaration in its own block, where the path falls through.
function followingStatements(declarator: TSESTree.VariableDeclarator): readonly TSESTree.Node[] {
  return (statementsOf(declarator.parent.parent) ?? []).filter(
    (statement) => statement.range[0] > declarator.range[1],
  );
}

function endsByReturning(following: readonly TSESTree.Node[]): boolean {
  const last = following.at(-1);
  return (
    last?.type === AST_NODE_TYPES.ReturnStatement || last?.type === AST_NODE_TYPES.ThrowStatement
  );
}

// Released on a path means a finally, or a release statement before each return and at the end.
function releasedOnEveryPath(handle: Handle, fn: TSESTree.Node): boolean {
  const calls = releaseCalls(handle);
  const { declarator } = handle;
  if (calls.length === 0) {
    return false;
  }
  if (calls.some((call) => inFinalizer(call, declarator))) {
    return true;
  }
  const callSet = new Set<TSESTree.Node>(calls);
  const following = followingStatements(declarator);
  return (
    returnsOf(fn)
      .filter((ret) => ret.range[0] > declarator.range[1])
      .every(
        (ret) =>
          calls.some((call) => insideRange(call, ret)) || releasedBefore(ret, callSet, declarator),
      ) &&
    (endsByReturning(following) ||
      following.some((statement) => isReleaseStatement(statement, callSet)))
  );
}

function isListenerFunction(fn: TSESTree.Node): boolean {
  const { parent } = fn;
  if (parent?.type === AST_NODE_TYPES.CallExpression) {
    const { callee } = parent;
    const name = callee.type === AST_NODE_TYPES.MemberExpression ? propertyName(callee) : undefined;
    return (
      parent.arguments.some((argument) => argument === fn) && LISTENER_METHODS.test(name ?? '')
    );
  }
  return (
    parent?.type === AST_NODE_TYPES.AssignmentExpression &&
    parent.right === fn &&
    parent.left.type === AST_NODE_TYPES.MemberExpression &&
    HANDLER_PROPERTY.test(propertyName(parent.left) ?? '')
  );
}

export const rule: TSESLint.RuleModule<'unreleasedSolver'> = {
  meta: {
    type: 'suggestion',
    docs: {
      description:
        'Disallow a z3 Solver, Optimize or Fixedpoint created per check and not released on every path',
    },
    schema: [],
    messages: {
      unreleasedSolver:
        'This solver is created for one check in code that runs many times, and release() is not called on every path. Its native (WebAssembly) memory is freed only when the JavaScript object is garbage collected, which a small worker heap rarely does, so repeated checks pile up native memory that never shrinks. Call release() in a finally after the check.',
    },
  },
  create(context) {
    return {
      NewExpression(node) {
        const declarator = handleDeclarator(node);
        const fn = ancestorsOf(node).find((ancestor) => isFunction(ancestor));
        if (declarator === undefined || fn === undefined) {
          return;
        }
        const handle: Handle = {
          declarator,
          references: context.sourceCode
            .getDeclaredVariables(declarator)
            .flatMap((variable) => variable.references),
        };
        if (
          !escapes(handle) &&
          !releasedOnEveryPath(handle, fn) &&
          (isListenerFunction(fn) || startsRepeatedly(context, node))
        ) {
          context.report({ node, messageId: 'unreleasedSolver' });
        }
      },
    };
  },
};

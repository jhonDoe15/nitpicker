import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { findVariable } from '../../../analysis/constant-resolution.mts';
import type { Context } from '../../../security/security-values.mts';
import { unwrapAwait } from '../../../typed/node-views.mts';
import { calleeName, isFunction, TYPE_WRAPPERS, unwrapOf } from '../../../typed/syntax-views.mts';
import { passNodes } from '../../bounded/pass-changes.mts';
import { namesIn, patternNames } from '../../repeats/loop-names.mts';
import { descendants, type EnclosingLoop } from '../../shapes/loop-shapes.mts';
import { withMadeValues } from '../part-values.mts';

type Variable = TSESLint.Scope.Variable;
type Pass = {
  readonly found: EnclosingLoop;
  readonly context: Context;
  readonly takesPart: (call: TSESTree.CallExpression, parts: readonly Variable[]) => boolean;
};
type Walk = {
  readonly list: TSESTree.Node;
  readonly item: TSESTree.Node;
  readonly body: TSESTree.Node;
};

function forEachWalk(node: TSESTree.Node): Walk | undefined {
  if (
    node.type !== AST_NODE_TYPES.CallExpression ||
    node.callee.type !== AST_NODE_TYPES.MemberExpression ||
    calleeName(node.callee) !== 'forEach'
  ) {
    return undefined;
  }
  const [callback] = node.arguments;
  if (callback === undefined || !isFunction(callback)) {
    return undefined;
  }
  const [item] = callback.params;
  return item === undefined ? undefined : { list: node.callee.object, item, body: callback.body };
}

function walkOf(node: TSESTree.Node): Walk | undefined {
  if (node.type !== AST_NODE_TYPES.ForOfStatement) {
    return forEachWalk(node);
  }
  const { left, right, body } = node;
  const item = left.type === AST_NODE_TYPES.VariableDeclaration ? left.declarations[0].id : left;
  return { list: right, item, body };
}

function emptyLists(nodes: readonly TSESTree.Node[]): ReadonlySet<TSESTree.Node> {
  return new Set(
    nodes.filter(
      (node) =>
        node.type === AST_NODE_TYPES.VariableDeclarator &&
        node.init?.type === AST_NODE_TYPES.ArrayExpression &&
        node.init.elements.length === 0,
    ),
  );
}

function filledBy(walk: Walk, empty: ReadonlySet<TSESTree.Node>, context: Context): Variable[] {
  const { visitorKeys } = context.sourceCode;
  const items = patternNames(walk.item);
  return descendants(walk.body, visitorKeys, isFunction)
    .filter((node) => node.type === AST_NODE_TYPES.CallExpression)
    .filter(
      (call) =>
        calleeName(call.callee) === 'push' &&
        call.arguments.some((argument) => {
          const read = namesIn(argument, visitorKeys);
          return items.some((item) => read.has(item));
        }),
    )
    .map(({ callee }) =>
      callee.type === AST_NODE_TYPES.MemberExpression &&
      callee.object.type === AST_NODE_TYPES.Identifier
        ? findVariable(context, callee, callee.object.name)
        : undefined,
    )
    .filter((variable) => variable !== undefined)
    .filter((variable) => variable.defs.some((def) => empty.has(def.node)));
}

function filledLists(parts: readonly Variable[], { found, context }: Pass): Variable[] {
  const nodes = passNodes(found, context.sourceCode.visitorKeys);
  const empty = emptyLists(nodes);
  return nodes.flatMap((node) => {
    const walk = walkOf(node);
    const walked =
      walk !== undefined &&
      parts.some((part) => part.references.some(({ identifier }) => identifier === walk.list));
    return walked ? filledBy(walk, empty, context) : [];
  });
}

function queriedRows(parts: readonly Variable[], { found, context, takesPart }: Pass): Variable[] {
  return passNodes(found, context.sourceCode.visitorKeys)
    .filter((node) => node.type === AST_NODE_TYPES.VariableDeclarator)
    .flatMap((declarator) => {
      const { id, init } = declarator;
      if (init === null || id.type !== AST_NODE_TYPES.Identifier) {
        return [];
      }
      const value = unwrapOf(init, TYPE_WRAPPERS);
      const call = value.type === AST_NODE_TYPES.AwaitExpression ? unwrapAwait(value) : undefined;
      return call?.type === AST_NODE_TYPES.CallExpression && takesPart(call, parts)
        ? context.sourceCode.getDeclaredVariables(declarator)
        : [];
    });
}

function grown(known: readonly Variable[], pass: Pass): readonly Variable[] {
  const added = [...filledLists(known, pass), ...queriedRows(known, pass)].filter(
    (variable) => !known.includes(variable),
  );
  return added.length === 0
    ? known
    : withMadeValues([...known, ...added], pass.found, pass.context);
}

export function withMadeParts(parts: readonly Variable[], pass: Pass): readonly Variable[] {
  return passNodes(pass.found, pass.context.sourceCode.visitorKeys)
    .filter((node) => node.type === AST_NODE_TYPES.VariableDeclarator)
    .reduce<readonly Variable[]>(
      (known) => grown(known, pass),
      withMadeValues(parts, pass.found, pass.context),
    );
}

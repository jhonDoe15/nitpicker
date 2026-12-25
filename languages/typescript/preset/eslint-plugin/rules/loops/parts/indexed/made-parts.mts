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

function walkOf(node: TSESTree.Node): Walk | undefined {
  if (node.type === AST_NODE_TYPES.ForOfStatement) {
    const { left, right, body } = node;
    const item = left.type === AST_NODE_TYPES.VariableDeclaration ? left.declarations[0].id : left;
    return { list: right, item, body };
  }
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

function startsEmpty(variable: Variable, nodes: readonly TSESTree.Node[]): boolean {
  return nodes.some(
    (node) =>
      node.type === AST_NODE_TYPES.VariableDeclarator &&
      node.init?.type === AST_NODE_TYPES.ArrayExpression &&
      node.init.elements.length === 0 &&
      variable.defs.some((def) => def.node === node),
  );
}

function filledBy(walk: Walk, nodes: readonly TSESTree.Node[], context: Context): Variable[] {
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
    .filter((variable) => startsEmpty(variable, nodes));
}

function filledLists(parts: readonly Variable[], { found, context }: Pass): Variable[] {
  const nodes = passNodes(found, context.sourceCode.visitorKeys);
  return nodes.flatMap((node) => {
    const walk = walkOf(node);
    const walked =
      walk !== undefined &&
      parts.some((part) => part.references.some(({ identifier }) => identifier === walk.list));
    return walked ? filledBy(walk, nodes, context) : [];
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

export function withMadeParts(parts: readonly Variable[], pass: Pass): readonly Variable[] {
  const known = withMadeValues(parts, pass.found, pass.context);
  const added = [...filledLists(known, pass), ...queriedRows(known, pass)].filter(
    (variable) => !known.includes(variable),
  );
  return added.length === 0 ? known : withMadeParts([...known, ...added], pass);
}

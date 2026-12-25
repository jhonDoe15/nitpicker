import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import type { SourceCode } from '../../../typed/node-views.mts';
import { contains, variableNamed } from '../../../analysis/ancestry/ancestry.mts';
import { isFunction } from '../../../typed/syntax-views.mts';
import { calledMember, memberChain, memberName, someNode } from '../repeated-runs.mts';
import { isAssignmentTarget } from '../receivers/read-only-uses.mts';

export type Walked = { readonly node: TSESTree.Node; readonly list: TSESTree.Node };

const { DefinitionType } = TSESLint.Scope;

function mentions(sourceCode: SourceCode, node: TSESTree.Node, list: string): boolean {
  return someNode(node, (child) => sourceCode.getText(child) === list);
}

function walksList(sourceCode: SourceCode, fn: TSESTree.Node, list: string): boolean {
  const call = fn.parent;
  if (call?.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  return [calledMember(call)?.object, call.arguments[0]].some(
    (walked) => walked !== undefined && walked !== fn && mentions(sourceCode, walked, list),
  );
}

function isItemOfList(
  sourceCode: SourceCode,
  variable: TSESLint.Scope.Variable,
  { node, list }: Walked,
): boolean {
  const text = sourceCode.getText(list);
  const found = variable.references.some((reference) => {
    const value = reference.writeExpr;
    return value !== undefined && value !== null && contains(value, node);
  });
  return (
    found ||
    variable.defs.some((definition) => {
      if (definition.type === DefinitionType.Parameter) {
        return isFunction(definition.node) && walksList(sourceCode, definition.node, text);
      }
      const loop = definition.parent?.parent;
      return loop?.type === AST_NODE_TYPES.ForOfStatement && mentions(sourceCode, loop.right, text);
    })
  );
}

function reachesItem(sourceCode: SourceCode, written: TSESTree.Node, walked: Walked): boolean {
  const list = sourceCode.getText(walked.list);
  return memberChain(written).some((link) => {
    if (link === walked.node) {
      return true;
    }
    if (link.type === AST_NODE_TYPES.MemberExpression) {
      return link.computed && sourceCode.getText(link.object) === list;
    }
    const variable =
      link.type === AST_NODE_TYPES.Identifier ? variableNamed(sourceCode, link) : undefined;
    return variable !== undefined && isItemOfList(sourceCode, variable, walked);
  });
}

function assignsKey(node: TSESTree.Node, names: ReadonlySet<string>): boolean {
  return (
    node.type === AST_NODE_TYPES.ObjectExpression &&
    node.properties.some(
      (property) =>
        property.type === AST_NODE_TYPES.Property &&
        property.key.type === AST_NODE_TYPES.Identifier &&
        names.has(property.key.name),
    )
  );
}

function assignedInto(node: TSESTree.Node, names: ReadonlySet<string>): TSESTree.Node | undefined {
  if (node.type !== AST_NODE_TYPES.CallExpression) {
    return undefined;
  }
  const callee = calledMember(node);
  const [target, ...sources] = node.arguments;
  return callee !== undefined &&
    memberName(callee) === 'assign' &&
    callee.object.type === AST_NODE_TYPES.Identifier &&
    callee.object.name === 'Object' &&
    sources.some((source) => assignsKey(source, names))
    ? target
    : undefined;
}

export function writesKey(
  sourceCode: SourceCode,
  loop: TSESTree.Node,
  { keys, ...walked }: Walked & { readonly keys: readonly string[] },
): boolean {
  const names = new Set(
    keys.flatMap((key) =>
      key
        .split('.')
        .filter((part) => !part.endsWith(')'))
        .slice(-1),
    ),
  );
  return someNode(loop, (node) => {
    if (node.type === AST_NODE_TYPES.MemberExpression) {
      const name = memberName(node);
      return (
        name !== undefined &&
        names.has(name) &&
        isAssignmentTarget(node) &&
        reachesItem(sourceCode, node.object, walked)
      );
    }
    const target = assignedInto(node, names);
    return target !== undefined && reachesItem(sourceCode, target, walked);
  });
}

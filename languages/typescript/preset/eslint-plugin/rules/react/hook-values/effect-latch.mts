import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { nameOf, variableNamed, type SourceCode } from '../../typed/node-views.mts';

function writtenValue(sourceCode: SourceCode, callee: TSESTree.Identifier): string[] {
  const definitions = variableNamed(sourceCode, callee)?.defs ?? [];
  return definitions.flatMap((definition) => {
    if (definition.type !== TSESLint.Scope.DefinitionType.Variable) {
      return [];
    }
    const pattern = definition.node.id;
    return pattern.type === AST_NODE_TYPES.ArrayPattern && pattern.elements[1] === definition.name
      ? [nameOf(pattern.elements[0]) ?? []].flat()
      : [];
  });
}

function writtenBy(sourceCode: SourceCode, node: TSESTree.Node): string[] {
  if (node.type === AST_NODE_TYPES.CallExpression) {
    return node.callee.type === AST_NODE_TYPES.Identifier
      ? writtenValue(sourceCode, node.callee)
      : [];
  }
  return node.type === AST_NODE_TYPES.AssignmentExpression &&
    node.left.type === AST_NODE_TYPES.MemberExpression &&
    nameOf(node.left.property) === 'current'
    ? [nameOf(node.left.object) ?? []].flat()
    : [];
}

function conditionOf(node: TSESTree.Node): TSESTree.Node | undefined {
  if (
    node.type === AST_NODE_TYPES.IfStatement ||
    node.type === AST_NODE_TYPES.ConditionalExpression
  ) {
    return node.test;
  }
  return node.type === AST_NODE_TYPES.LogicalExpression ? node.left : undefined;
}

export function isLatched(
  sourceCode: SourceCode,
  inside: readonly TSESTree.Node[],
  within: (node: TSESTree.Node) => readonly TSESTree.Node[],
): boolean {
  const names = new Set(inside.flatMap((node) => writtenBy(sourceCode, node)));
  const reads = (node: TSESTree.Node): boolean =>
    [node, ...within(node)].some(
      (part) => part.type === AST_NODE_TYPES.Identifier && names.has(part.name),
    );
  if (names.size === 0) {
    return false;
  }
  for (const node of inside) {
    if (
      node.type === AST_NODE_TYPES.VariableDeclarator &&
      node.id.type === AST_NODE_TYPES.Identifier &&
      node.init !== null &&
      reads(node.init)
    ) {
      names.add(node.id.name);
    }
  }
  return inside.some((node) => {
    const condition = conditionOf(node);
    return condition !== undefined && reads(condition);
  });
}

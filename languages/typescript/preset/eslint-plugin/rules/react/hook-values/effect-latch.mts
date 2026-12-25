import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { nameOf, type SourceCode } from '../../typed/node-views.mts';
import { variableNamed } from '../../analysis/ancestry/ancestry.mts';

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

function besideSetter(sourceCode: SourceCode, callee: TSESTree.Identifier): string[] {
  if (!callee.name.startsWith('set')) {
    return [];
  }
  const rest = callee.name.slice('set'.length);
  const value = rest.charAt(0).toLowerCase() + rest.slice(1);
  const beside = (variableNamed(sourceCode, callee)?.defs ?? []).some(
    (definition) =>
      definition.type === TSESLint.Scope.DefinitionType.Variable &&
      definition.node.id.type === AST_NODE_TYPES.ObjectPattern &&
      definition.node.id.properties.some(
        (property) => property.type === AST_NODE_TYPES.Property && nameOf(property.key) === value,
      ),
  );
  return beside ? [value] : [];
}

const FILLING: ReadonlySet<string | undefined> = new Set(['add', 'set', 'push']);

function currentOf(node: TSESTree.Node): string[] {
  return node.type === AST_NODE_TYPES.MemberExpression && nameOf(node.property) === 'current'
    ? [nameOf(node.object) ?? []].flat()
    : [];
}

function writtenBy(sourceCode: SourceCode, node: TSESTree.Node): string[] {
  if (node.type === AST_NODE_TYPES.AssignmentExpression) {
    return currentOf(node.left);
  }
  if (node.type !== AST_NODE_TYPES.CallExpression) {
    return [];
  }
  const { callee } = node;
  if (callee.type === AST_NODE_TYPES.Identifier) {
    return [...writtenValue(sourceCode, callee), ...besideSetter(sourceCode, callee)];
  }
  return callee.type === AST_NODE_TYPES.MemberExpression && FILLING.has(nameOf(callee.property))
    ? currentOf(callee.object)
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
  function reads(node: TSESTree.Node): boolean {
    return [node, ...within(node)].some(
      (part) => part.type === AST_NODE_TYPES.Identifier && names.has(part.name),
    );
  }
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

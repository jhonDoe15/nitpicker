import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { variableNamed, type SourceCode } from '../../typed/node-views.mts';
import type { FunctionNode } from '../../typed/syntax-views.mts';
import { freshValue, plainExpression, returnedExpressions } from '../stores/fresh-values.mts';

const HOOK_NAME = /^use(?:$|[A-Z])/u;

export function isEmptyLiteral(node: TSESTree.Node): boolean {
  const plain = plainExpression(node);
  return (
    (plain.type === AST_NODE_TYPES.ArrayExpression && plain.elements.length === 0) ||
    (plain.type === AST_NODE_TYPES.ObjectExpression && plain.properties.length === 0)
  );
}

function isWritten(node: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.Literal ||
    (node.type === AST_NODE_TYPES.TemplateLiteral && node.expressions.length === 0)
  );
}

function localValue(
  sourceCode: SourceCode,
  name: TSESTree.Identifier,
): TSESTree.Expression | undefined {
  const [definition, ...others] = variableNamed(sourceCode, name)?.defs ?? [];
  return others.length === 0 &&
    definition?.type === TSESLint.Scope.DefinitionType.Variable &&
    definition.parent.kind === 'const'
    ? (definition.node.init ?? undefined)
    : undefined;
}

function isFixedName(sourceCode: SourceCode, name: TSESTree.Identifier): boolean {
  const variable = variableNamed(sourceCode, name);
  const definition = variable?.defs.at(0);
  if (variable === undefined || definition === undefined) {
    return true;
  }
  const init = localValue(sourceCode, name);
  return (
    definition.type === TSESLint.Scope.DefinitionType.ImportBinding ||
    variable.scope.variableScope.block.type === AST_NODE_TYPES.Program ||
    (init !== undefined && isWritten(plainExpression(init)))
  );
}

function isChangingKey(sourceCode: SourceCode, key: TSESTree.Node): boolean {
  const plain = plainExpression(key);
  if (plain.type === AST_NODE_TYPES.MemberExpression) {
    return isChangingKey(sourceCode, plain.object);
  }
  if (plain.type === AST_NODE_TYPES.Identifier) {
    return !isFixedName(sourceCode, plain);
  }
  return !isWritten(plain);
}

function isGetByKey(sourceCode: SourceCode, call: TSESTree.CallExpression): boolean {
  const callee = plainExpression(call.callee);
  const [key] = call.arguments;
  return (
    callee.type === AST_NODE_TYPES.MemberExpression &&
    callee.property.type === AST_NODE_TYPES.Identifier &&
    callee.property.name === 'get' &&
    key !== undefined &&
    isChangingKey(sourceCode, key)
  );
}

function isKeyedMember(
  sourceCode: SourceCode,
  member: TSESTree.MemberExpression,
  seen: Set<TSESTree.Node>,
): boolean {
  return (
    (member.computed && isChangingKey(sourceCode, member.property)) ||
    isLookupByKey(sourceCode, member.object, seen)
  );
}

function isLookupByKey(
  sourceCode: SourceCode,
  node: TSESTree.Node,
  seen = new Set<TSESTree.Node>(),
): boolean {
  const plain = plainExpression(node);
  if (seen.has(plain)) {
    return false;
  }
  seen.add(plain);
  switch (plain.type) {
    case AST_NODE_TYPES.MemberExpression:
      return isKeyedMember(sourceCode, plain, seen);
    case AST_NODE_TYPES.CallExpression:
      return isGetByKey(sourceCode, plain);
    case AST_NODE_TYPES.LogicalExpression:
      return isLookupByKey(sourceCode, plain.right, seen);
    case AST_NODE_TYPES.Identifier: {
      const init = localValue(sourceCode, plain);
      return init !== undefined && isLookupByKey(sourceCode, init, seen);
    }
    default:
      return false;
  }
}

function calledName(callee: TSESTree.Node): string {
  if (callee.type === AST_NODE_TYPES.Identifier) {
    return callee.name;
  }
  return callee.type === AST_NODE_TYPES.MemberExpression &&
    callee.property.type === AST_NODE_TYPES.Identifier
    ? callee.property.name
    : '';
}

function declaredValue(sourceCode: SourceCode, name: TSESTree.Identifier): TSESTree.Node[] {
  const definition = variableNamed(sourceCode, name)?.defs.at(0);
  return definition?.type === TSESLint.Scope.DefinitionType.Variable &&
    definition.node.init !== null
    ? [definition.node.init]
    : [];
}

function operands(node: TSESTree.Node): TSESTree.Node[] {
  switch (node.type) {
    case AST_NODE_TYPES.LogicalExpression:
    case AST_NODE_TYPES.BinaryExpression:
      return [node.left, node.right];
    case AST_NODE_TYPES.UnaryExpression:
      return [node.argument];
    default:
      return [];
  }
}

function hookSources(sourceCode: SourceCode, node: TSESTree.Node): TSESTree.Node[] {
  switch (node.type) {
    case AST_NODE_TYPES.MemberExpression:
      return [node.object];
    case AST_NODE_TYPES.CallExpression:
      return node.callee.type === AST_NODE_TYPES.MemberExpression ? [node.callee.object] : [];
    case AST_NODE_TYPES.Identifier:
      return declaredValue(sourceCode, node);
    default:
      return operands(node);
  }
}

function isFromHook(sourceCode: SourceCode, node: TSESTree.Node): boolean {
  const pending = [node];
  const seen = new Set<TSESTree.Node>();
  for (const current of pending) {
    const plain = plainExpression(current);
    if (seen.has(plain)) {
      continue;
    }
    seen.add(plain);
    if (
      plain.type === AST_NODE_TYPES.CallExpression &&
      HOOK_NAME.test(calledName(plainExpression(plain.callee)))
    ) {
      return true;
    }
    pending.push(...hookSources(sourceCode, plain));
  }
  return false;
}

function isLoadingGuard(sourceCode: SourceCode, node: TSESTree.Node): boolean {
  return isFromHook(sourceCode, node) && !isLookupByKey(sourceCode, node);
}

export function propBranches(sourceCode: SourceCode, node: TSESTree.Node): TSESTree.Node[] {
  const plain = plainExpression(node);
  if (plain.type === AST_NODE_TYPES.ConditionalExpression) {
    const sides = [plain.consequent, plain.alternate].flatMap((side) =>
      propBranches(sourceCode, side),
    );
    return isLoadingGuard(sourceCode, plain.test)
      ? sides.filter((side) => !isEmptyLiteral(side))
      : sides;
  }
  if (plain.type !== AST_NODE_TYPES.LogicalExpression || plain.operator === '&&') {
    return [plain];
  }
  const fallback = isLoadingGuard(sourceCode, plain.left)
    ? []
    : propBranches(sourceCode, plain.right);
  return [...propBranches(sourceCode, plain.left), ...fallback];
}

function selectedBranches(sourceCode: SourceCode, node: TSESTree.Node): TSESTree.Node[] {
  const plain = plainExpression(node);
  if (plain.type === AST_NODE_TYPES.ConditionalExpression) {
    return [plain.consequent, plain.alternate]
      .filter((side) => !isEmptyLiteral(side))
      .flatMap((side) => selectedBranches(sourceCode, side));
  }
  if (plain.type !== AST_NODE_TYPES.LogicalExpression || plain.operator === '&&') {
    return [plain];
  }
  const fallback = isLookupByKey(sourceCode, plain.left)
    ? selectedBranches(sourceCode, plain.right)
    : [];
  return [...selectedBranches(sourceCode, plain.left), ...fallback];
}

export function freshStored(sourceCode: SourceCode, node: TSESTree.Node): string | undefined {
  return selectedBranches(sourceCode, node)
    .map((branch) => freshValue(branch))
    .find((described) => described !== undefined);
}

export function freshSelected(sourceCode: SourceCode, selector: FunctionNode): string | undefined {
  const returned = returnedExpressions(selector);
  return returned
    .filter((expression) => returned.length === 1 || !isEmptyLiteral(expression))
    .map((expression) => freshStored(sourceCode, expression))
    .find((described) => described !== undefined);
}

import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { calleeName } from '../../../test-assertions/dropped-callback/no-dropped-test-callback.mts';
import type { SourceCode } from '../../typed/node-views.mts';
import { variableNamed } from '../../analysis/ancestry/ancestry.mts';
import type { FunctionNode } from '../../typed/syntax-views.mts';
import {
  freshValue,
  plainExpression,
  returnedExpressions,
} from '../module-values/fresh-values.mts';
import { leafItems, chainEnd } from '../../../../../../../shared/traversal.mts';
import { appendAll } from '../../../../../../../shared/lists/lists.mts';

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

function keyRoot(key: TSESTree.Node): TSESTree.Node {
  const start = plainExpression(key);
  return chainEnd(start, (node) =>
    node.type === AST_NODE_TYPES.MemberExpression ? plainExpression(node.object) : undefined,
  );
}

function isChangingKey(sourceCode: SourceCode, key: TSESTree.Node): boolean {
  const root = keyRoot(key);
  return root.type === AST_NODE_TYPES.Identifier
    ? !isFixedName(sourceCode, root)
    : !isWritten(root);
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

function isKeyedAccess(sourceCode: SourceCode, node: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.MemberExpression &&
    node.computed &&
    isChangingKey(sourceCode, node.property)
  );
}

function lookupSource(sourceCode: SourceCode, node: TSESTree.Node): TSESTree.Node | undefined {
  if (node.type === AST_NODE_TYPES.MemberExpression) {
    return isKeyedAccess(sourceCode, node) ? undefined : node.object;
  }
  if (node.type === AST_NODE_TYPES.LogicalExpression) {
    return node.right;
  }
  return node.type === AST_NODE_TYPES.Identifier ? localValue(sourceCode, node) : undefined;
}

function isLookupByKey(sourceCode: SourceCode, node: TSESTree.Node): boolean {
  const start = plainExpression(node);
  const seen = new Set<TSESTree.Node>([start]);
  const last = chainEnd(start, (current) => {
    const source = lookupSource(sourceCode, current);
    const next = source === undefined ? undefined : plainExpression(source);
    if (next === undefined || seen.has(next)) {
      return undefined;
    }
    seen.add(next);
    return next;
  });
  return last.type === AST_NODE_TYPES.CallExpression
    ? isGetByKey(sourceCode, last)
    : isKeyedAccess(sourceCode, last);
}

function declaredValue(sourceCode: SourceCode, name: TSESTree.Identifier): TSESTree.Node[] {
  const definition = variableNamed(sourceCode, name)?.defs.at(0);
  return definition?.type === TSESLint.Scope.DefinitionType.Variable &&
    definition.node.init !== null
    ? [definition.node.init]
    : [];
}

function operands(node: TSESTree.Node): TSESTree.Node[] {
  if (
    node.type === AST_NODE_TYPES.LogicalExpression ||
    node.type === AST_NODE_TYPES.BinaryExpression
  ) {
    return [node.left, node.right];
  }
  return node.type === AST_NODE_TYPES.UnaryExpression ? [node.argument] : [];
}

function hookSources(sourceCode: SourceCode, node: TSESTree.Node): TSESTree.Node[] {
  if (node.type === AST_NODE_TYPES.MemberExpression) {
    return [node.object];
  }
  if (node.type === AST_NODE_TYPES.CallExpression) {
    return node.callee.type === AST_NODE_TYPES.MemberExpression ? [node.callee.object] : [];
  }
  return node.type === AST_NODE_TYPES.Identifier ? declaredValue(sourceCode, node) : operands(node);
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
      HOOK_NAME.test(calleeName(plainExpression(plain.callee)))
    ) {
      return true;
    }
    appendAll(pending, hookSources(sourceCode, plain));
  }
  return false;
}

function isLoadingGuard(sourceCode: SourceCode, node: TSESTree.Node): boolean {
  return isFromHook(sourceCode, node) && !isLookupByKey(sourceCode, node);
}

type Side = { readonly node: TSESTree.Node; readonly filled: boolean };

function propSides(sourceCode: SourceCode, { node, filled }: Side): Side[] | undefined {
  if (node.type === AST_NODE_TYPES.ConditionalExpression) {
    const guarded = filled || isLoadingGuard(sourceCode, node.test);
    return [node.consequent, node.alternate].map((side) => ({
      node: plainExpression(side),
      filled: guarded,
    }));
  }
  if (node.type !== AST_NODE_TYPES.LogicalExpression || node.operator === '&&') {
    return undefined;
  }
  const sides = isLoadingGuard(sourceCode, node.left) ? [node.left] : [node.left, node.right];
  return sides.map((side) => ({ node: plainExpression(side), filled }));
}

export function propBranches(sourceCode: SourceCode, node: TSESTree.Node): TSESTree.Node[] {
  const root = { node: plainExpression(node), filled: false };
  return leafItems<Side>(root, (side) => propSides(sourceCode, side))
    .filter((side) => !(side.filled && isEmptyLiteral(side.node)))
    .map((side) => side.node);
}

function selectedSides(sourceCode: SourceCode, node: TSESTree.Node): TSESTree.Node[] | undefined {
  if (node.type === AST_NODE_TYPES.ConditionalExpression) {
    return [node.consequent, node.alternate]
      .filter((side) => !isEmptyLiteral(side))
      .map((side) => plainExpression(side));
  }
  if (node.type !== AST_NODE_TYPES.LogicalExpression || node.operator === '&&') {
    return undefined;
  }
  const sides = isLookupByKey(sourceCode, node.left) ? [node.left, node.right] : [node.left];
  return sides.map((side) => plainExpression(side));
}

function selectedBranches(sourceCode: SourceCode, node: TSESTree.Node): TSESTree.Node[] {
  return leafItems(plainExpression(node), (side) => selectedSides(sourceCode, side));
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

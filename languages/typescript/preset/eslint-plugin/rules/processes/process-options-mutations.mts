import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import type { SourceContext } from '../analysis/constant-resolution.mts';
import { chainOf, variableNamed } from '../typed/node-views.mts';
import { appendAll } from '../../../../../../shared/lists/lists.mts';
import { chainEnd } from '../../../../../../shared/traversal.mts';

type TypeWrapper =
  TSESTree.TSAsExpression | TSESTree.TSSatisfiesExpression | TSESTree.TSNonNullExpression;

const { DefinitionType } = TSESLint.Scope;
const MUTATING_PARENTS = new Set<string>([
  AST_NODE_TYPES.AssignmentExpression,
  AST_NODE_TYPES.UpdateExpression,
  AST_NODE_TYPES.CallExpression,
  AST_NODE_TYPES.NewExpression,
  AST_NODE_TYPES.ReturnStatement,
  AST_NODE_TYPES.ArrowFunctionExpression,
  AST_NODE_TYPES.Property,
  AST_NODE_TYPES.ArrayExpression,
]);

function isTypeWrapper(node: TSESTree.Node | undefined): node is TypeWrapper {
  return (
    node?.type === AST_NODE_TYPES.TSAsExpression ||
    node?.type === AST_NODE_TYPES.TSSatisfiesExpression ||
    node?.type === AST_NODE_TYPES.TSNonNullExpression
  );
}

function unwrapped(node: TSESTree.Node | undefined): TSESTree.Node | undefined {
  return chainOf(node, (current) => (isTypeWrapper(current) ? current.expression : undefined)).at(
    -1,
  );
}

function wraps(parent: TSESTree.Node | undefined, child: TSESTree.Node): parent is TSESTree.Node {
  return (
    (parent?.type === AST_NODE_TYPES.MemberExpression && parent.object === child) ||
    (isTypeWrapper(parent) && parent.expression === child)
  );
}

function throughMembers(identifier: TSESTree.Node): TSESTree.Node {
  return chainEnd(identifier, (current) =>
    wraps(current.parent, current) ? current.parent : undefined,
  );
}

function aliasOf(identifier: TSESTree.Node): TSESTree.Identifier | undefined {
  const value = chainEnd(identifier, (current) =>
    isTypeWrapper(current.parent) ? current.parent : undefined,
  );
  const parent = value.parent;
  return parent?.type === AST_NODE_TYPES.VariableDeclarator &&
    parent.init === value &&
    parent.id.type === AST_NODE_TYPES.Identifier &&
    parent.parent.kind === 'const'
    ? parent.id
    : undefined;
}

function canMutate(identifier: TSESTree.Node): boolean {
  const parent = throughMembers(identifier).parent;
  if (parent === undefined) {
    return false;
  }
  return (
    MUTATING_PARENTS.has(parent.type) ||
    (parent.type === AST_NODE_TYPES.UnaryExpression && parent.operator === 'delete')
  );
}

function initializerAliases(variable: TSESLint.Scope.Variable): TSESTree.Identifier[] {
  const definition = variable.defs[0];
  const initializer = unwrapped(
    definition?.type === DefinitionType.Variable ? (definition.node.init ?? undefined) : undefined,
  );
  return initializer?.type === AST_NODE_TYPES.Identifier ? [initializer] : [];
}

function inspectReferences(
  context: SourceContext,
  variable: TSESLint.Scope.Variable,
  call: TSESTree.Node,
): { mutated: boolean; aliases: TSESTree.Identifier[] } {
  const aliases = initializerAliases(variable);
  const callScope = context.sourceCode.getScope(call).variableScope;
  for (const reference of variable.references) {
    const name = reference.identifier;
    const afterCall = reference.from.variableScope === callScope && name.range[0] >= call.range[0];
    if (reference.init || afterCall) {
      continue;
    }
    const alias = aliasOf(name);
    if (alias !== undefined) {
      aliases.push(alias);
    } else if (canMutate(name)) {
      return { mutated: true, aliases };
    }
  }
  return { mutated: false, aliases };
}

export function optionsMayChange(
  context: SourceContext,
  node: TSESTree.Node | undefined,
  call: TSESTree.Node,
): boolean {
  const initial = unwrapped(node);
  if (initial?.type !== AST_NODE_TYPES.Identifier) {
    return false;
  }
  const pending = [initial];
  const visited = new Set<TSESLint.Scope.Variable>();
  for (const identifier of pending) {
    const variable = variableNamed(context.sourceCode, identifier);
    if (variable === undefined || variable.defs.length === 0 || visited.has(variable)) {
      continue;
    }
    visited.add(variable);
    const inspected = inspectReferences(context, variable, call);
    if (inspected.mutated) {
      return true;
    }
    appendAll(pending, inspected.aliases);
  }
  return false;
}

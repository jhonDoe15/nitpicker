import { AST_NODE_TYPES, ASTUtils, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { chainOf, depthFirst } from '../../../../../../shared/traversal.mts';

export type Context = Readonly<TSESLint.RuleContext<'unsetFilter', []>>;
type Filtered = {
  readonly node: TSESTree.Identifier;
  readonly variable: TSESLint.Scope.Variable;
};

function variableOf(
  context: Context,
  identifier: TSESTree.Identifier,
): TSESLint.Scope.Variable | undefined {
  return (
    ASTUtils.findVariable(context.sourceCode.getScope(identifier), identifier.name) ?? undefined
  );
}

function propertyNamed(
  object: TSESTree.ObjectExpression,
  wanted: string,
): TSESTree.Node | undefined {
  for (const property of object.properties) {
    if (
      property.type === AST_NODE_TYPES.Property &&
      !property.computed &&
      property.key.type === AST_NODE_TYPES.Identifier &&
      property.key.name === wanted
    ) {
      return property.value;
    }
  }
  return undefined;
}

function constantObject(context: Context, identifier: TSESTree.Identifier): TSESTree.Node {
  const [definition] = variableOf(context, identifier)?.defs ?? [];
  const constant =
    definition?.type === TSESLint.Scope.DefinitionType.Variable &&
    definition.parent.kind === 'const';
  return (constant ? definition.node.init : undefined) ?? identifier;
}

function optionalRoot(member: TSESTree.MemberExpression): TSESTree.Node | undefined {
  const innermost = chainOf<TSESTree.MemberExpression>(member, ({ object }) =>
    object.type === AST_NODE_TYPES.MemberExpression ? object : undefined,
  ).at(-1);
  return innermost?.optional === true ? innermost.object : undefined;
}

function inner(node: TSESTree.Node): TSESTree.Node | undefined {
  if (
    node.type === AST_NODE_TYPES.ChainExpression ||
    node.type === AST_NODE_TYPES.TSNonNullExpression ||
    node.type === AST_NODE_TYPES.TSAsExpression ||
    node.type === AST_NODE_TYPES.TSSatisfiesExpression
  ) {
    return node.expression;
  }
  return node.type === AST_NODE_TYPES.MemberExpression ? optionalRoot(node) : undefined;
}

function rootOf(value: TSESTree.Node): TSESTree.Identifier | undefined {
  const last = chainOf(value, inner).at(-1);
  return last?.type === AST_NODE_TYPES.Identifier ? last : undefined;
}

function valuesOf(object: TSESTree.Node): TSESTree.Node[] {
  if (object.type !== AST_NODE_TYPES.ObjectExpression) {
    return [];
  }
  return object.properties.flatMap((property) =>
    property.type === AST_NODE_TYPES.Property ? [property.value] : [],
  );
}

function nestedObjects(object: TSESTree.Node): TSESTree.Node[] {
  return valuesOf(object).filter((value) => value.type === AST_NODE_TYPES.ObjectExpression);
}

export function filteredNames(context: Context, argument: TSESTree.ObjectExpression): Filtered[] {
  const where = propertyNamed(argument, 'where');
  if (where === undefined) {
    return [];
  }
  const filter = where.type === AST_NODE_TYPES.Identifier ? constantObject(context, where) : where;
  return [...depthFirst(filter, nestedObjects)].flatMap(valuesOf).flatMap((value) => {
    const node = rootOf(value);
    const variable = node === undefined ? undefined : variableOf(context, node);
    return node === undefined || variable === undefined ? [] : [{ node, variable }];
  });
}

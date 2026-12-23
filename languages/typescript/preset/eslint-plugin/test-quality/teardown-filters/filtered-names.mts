import { AST_NODE_TYPES, ASTUtils, type TSESLint, type TSESTree } from '@typescript-eslint/utils';

export type Context = Readonly<TSESLint.RuleContext<'unsetFilter', []>>;
export type Filtered = {
  readonly node: TSESTree.Identifier;
  readonly variable: TSESLint.Scope.Variable;
};

const MAX_DEPTH = 8;

export function variableOf(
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

function constantObject(
  context: Context,
  identifier: TSESTree.Identifier,
): TSESTree.ObjectExpression | undefined {
  const [definition] = variableOf(context, identifier)?.defs ?? [];
  if (definition?.type !== 'Variable' || definition.parent.kind !== 'const') {
    return undefined;
  }
  const { init } = definition.node;
  return init?.type === AST_NODE_TYPES.ObjectExpression ? init : undefined;
}

function rootOf(value: TSESTree.Node): TSESTree.Identifier | undefined {
  let node = value;
  for (;;) {
    switch (node.type) {
      case AST_NODE_TYPES.ChainExpression:
      case AST_NODE_TYPES.TSNonNullExpression:
      case AST_NODE_TYPES.TSAsExpression:
      case AST_NODE_TYPES.TSSatisfiesExpression:
        node = node.expression;
        break;
      case AST_NODE_TYPES.MemberExpression:
        while (node.object.type === AST_NODE_TYPES.MemberExpression) {
          node = node.object;
        }
        if (!node.optional) {
          return undefined;
        }
        node = node.object;
        break;
      case AST_NODE_TYPES.Identifier:
        return node;
      default:
        return undefined;
    }
  }
}

type Pending = { readonly filter: TSESTree.Node; readonly depth: number };

function identifiersIn(context: Context, where: TSESTree.Node): TSESTree.Identifier[] {
  const found: TSESTree.Identifier[] = [];
  const pending: Pending[] = [{ filter: where, depth: 0 }];
  for (const { filter, depth } of pending) {
    const object =
      filter.type === AST_NODE_TYPES.Identifier ? constantObject(context, filter) : filter;
    if (depth > MAX_DEPTH || object?.type !== AST_NODE_TYPES.ObjectExpression) {
      continue;
    }
    for (const property of object.properties) {
      if (property.type !== AST_NODE_TYPES.Property) {
        continue;
      }
      if (property.value.type === AST_NODE_TYPES.ObjectExpression) {
        pending.push({ filter: property.value, depth: depth + 1 });
        continue;
      }
      const identifier = rootOf(property.value);
      if (identifier !== undefined) {
        found.push(identifier);
      }
    }
  }
  return found;
}

export function filteredNames(context: Context, argument: TSESTree.ObjectExpression): Filtered[] {
  const filter = propertyNamed(argument, 'where');
  if (filter === undefined) {
    return [];
  }
  return identifiersIn(context, filter).flatMap((node) => {
    const variable = variableOf(context, node);
    return variable === undefined ? [] : [{ node, variable }];
  });
}

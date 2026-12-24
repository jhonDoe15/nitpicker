import { AST_NODE_TYPES as AST, type TSESLint, type TSESTree } from '@typescript-eslint/utils';

export type Bindings = ReadonlyMap<string, string>;
export type Keys = TSESLint.SourceCode['visitorKeys'];

export function parentOf(node: TSESTree.Node): TSESTree.Node | undefined {
  return node.parent;
}

export function isFunctionNode(node: TSESTree.Node): node is TSESTree.FunctionLike {
  return (
    node.type === AST.ArrowFunctionExpression ||
    node.type === AST.FunctionExpression ||
    node.type === AST.FunctionDeclaration
  );
}

function isNode(value: unknown): value is TSESTree.Node {
  return typeof value === 'object' && value !== null && 'type' in value;
}

function childrenOf(node: TSESTree.Node, keys: Keys): TSESTree.Node[] {
  return (keys[node.type] ?? []).flatMap((key) => {
    const child: unknown = Reflect.get(node, key);
    return [child].flat().filter(isNode);
  });
}

export function* childNodes(root: TSESTree.Node, keys: Keys): Generator<TSESTree.Node> {
  const pending: TSESTree.Node[] = [root];
  for (const node of pending) {
    yield node;
    for (const child of childrenOf(node, keys)) {
      pending.push(child);
    }
  }
}

function innermostObject(init: TSESTree.Node | undefined): TSESTree.Node | undefined {
  const chain = [init];
  for (const node of chain) {
    if (node?.type === AST.MemberExpression) {
      chain.push(node.object);
    }
  }
  return chain.at(-1);
}

function requiredModule(init: TSESTree.Node | undefined): string | undefined {
  const call = innermostObject(init);
  if (call?.type !== AST.CallExpression || call.callee.type !== AST.Identifier) {
    return undefined;
  }
  const [given] = call.arguments;
  return call.callee.name === 'require' && given?.type === AST.Literal
    ? String(given.value)
    : undefined;
}

function declaredNames(pattern: TSESTree.Node, keys: Keys): string[] {
  return [...childNodes(pattern, keys)].flatMap((node) =>
    node.type === AST.Identifier ? [node.name] : [],
  );
}

function importedBy(statement: TSESTree.Statement, keys: Keys): (readonly [string, string])[] {
  if (statement.type === AST.ImportDeclaration) {
    return statement.specifiers.map((specifier) => [specifier.local.name, statement.source.value]);
  }
  if (
    statement.type === AST.TSImportEqualsDeclaration &&
    statement.moduleReference.type === AST.TSExternalModuleReference
  ) {
    return [[statement.id.name, statement.moduleReference.expression.value]];
  }
  if (statement.type !== AST.VariableDeclaration) {
    return [];
  }
  return statement.declarations.flatMap(({ id, init }) => {
    const module = requiredModule(init ?? undefined);
    return module === undefined
      ? []
      : declaredNames(id, keys).map((name) => [name, module] as const);
  });
}

export function importedBindings(program: TSESTree.Program, keys: Keys): Bindings {
  return new Map(program.body.flatMap((statement) => importedBy(statement, keys)));
}

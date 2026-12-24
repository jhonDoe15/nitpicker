import { AST_NODE_TYPES as AST, type TSESLint, type TSESTree } from '@typescript-eslint/utils';

export type Bindings = ReadonlyMap<string, string>;
export type Keys = TSESLint.SourceCode['visitorKeys'];

export function parentOf(node: TSESTree.Node): TSESTree.Node | undefined {
  return node.parent ?? undefined;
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

export function* childNodes(root: TSESTree.Node, keys: Keys): Generator<TSESTree.Node> {
  const pending: TSESTree.Node[] = [root];
  for (let node = pending.pop(); node !== undefined; node = pending.pop()) {
    yield node;
    for (const key of keys[node.type] ?? []) {
      const child: unknown = Reflect.get(node, key);
      pending.push(...[child].flat().filter(isNode));
    }
  }
}

function requiredModule(init: TSESTree.Node | null): string | undefined {
  let call = init;
  while (call?.type === AST.MemberExpression) {
    call = call.object;
  }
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

export function importedBindings(program: TSESTree.Program, keys: Keys): Bindings {
  const found = new Map<string, string>();
  for (const statement of program.body) {
    if (statement.type === AST.ImportDeclaration) {
      for (const specifier of statement.specifiers) {
        found.set(specifier.local.name, statement.source.value);
      }
    }
    if (
      statement.type === AST.TSImportEqualsDeclaration &&
      statement.moduleReference.type === AST.TSExternalModuleReference
    ) {
      const { value } = statement.moduleReference.expression;
      found.set(statement.id.name, String(value));
    }
    if (statement.type === AST.VariableDeclaration) {
      for (const { id, init } of statement.declarations) {
        const module = requiredModule(init);
        if (module === undefined) {
          continue;
        }
        for (const name of declaredNames(id, keys)) {
          found.set(name, module);
        }
      }
    }
  }
  return found;
}

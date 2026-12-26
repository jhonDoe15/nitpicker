import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { stringValue } from '../constant-resolution.mts';

type ModuleBindings = {
  readonly named: Map<string, string>;
  readonly namespaces: Set<string>;
};

type IdentifierProperty = TSESTree.Property & {
  readonly key: TSESTree.Identifier;
  readonly value: TSESTree.Identifier;
};

function importedName(specifier: TSESTree.ImportSpecifier): string {
  return specifier.imported.type === AST_NODE_TYPES.Identifier
    ? specifier.imported.name
    : specifier.imported.value;
}

function addImportBindings(statement: TSESTree.ImportDeclaration, bindings: ModuleBindings): void {
  if (statement.importKind === 'type') {
    return;
  }
  for (const specifier of statement.specifiers) {
    if (specifier.type === AST_NODE_TYPES.ImportSpecifier) {
      bindings.named.set(specifier.local.name, importedName(specifier));
    } else {
      bindings.namespaces.add(specifier.local.name);
    }
  }
}

function isRequireOf(init: TSESTree.Expression | undefined, modules: ReadonlySet<string>): boolean {
  const source =
    init?.type === AST_NODE_TYPES.CallExpression ? stringValue(init.arguments[0]) : undefined;
  return (
    init?.type === AST_NODE_TYPES.CallExpression &&
    init.callee.type === AST_NODE_TYPES.Identifier &&
    init.callee.name === 'require' &&
    source !== undefined &&
    modules.has(source)
  );
}

function isIdentifierProperty(property: TSESTree.Node): property is IdentifierProperty {
  return (
    property.type === AST_NODE_TYPES.Property &&
    property.key.type === AST_NODE_TYPES.Identifier &&
    property.value.type === AST_NODE_TYPES.Identifier
  );
}

function addRequireBindings(pattern: TSESTree.BindingName, bindings: ModuleBindings): void {
  if (pattern.type === AST_NODE_TYPES.Identifier) {
    bindings.namespaces.add(pattern.name);
  }
  if (pattern.type !== AST_NODE_TYPES.ObjectPattern) {
    return;
  }
  for (const property of pattern.properties.filter(isIdentifierProperty)) {
    bindings.named.set(property.value.name, property.key.name);
  }
}

function addStatementBindings(
  statement: TSESTree.ProgramStatement,
  modules: ReadonlySet<string>,
  bindings: ModuleBindings,
): void {
  if (statement.type === AST_NODE_TYPES.ImportDeclaration && modules.has(statement.source.value)) {
    addImportBindings(statement, bindings);
  }
  if (statement.type !== AST_NODE_TYPES.VariableDeclaration) {
    return;
  }
  for (const declarator of statement.declarations) {
    if (isRequireOf(declarator.init ?? undefined, modules)) {
      addRequireBindings(declarator.id, bindings);
    }
  }
}

export function moduleBindings(
  program: TSESTree.Program,
  modules: ReadonlySet<string>,
): ModuleBindings {
  const bindings: ModuleBindings = { named: new Map(), namespaces: new Set() };
  for (const statement of program.body) {
    addStatementBindings(statement, modules, bindings);
  }
  return bindings;
}

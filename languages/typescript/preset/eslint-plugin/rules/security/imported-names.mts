import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { stringValue } from '../analysis/constant-resolution.mts';
import { cachedValue } from '../../../../../../shared/values/caching/cached-value.mts';
import { chainOf } from '../../../../../../shared/traversal.mts';
import { memberName, staticKey, unwrapped } from './security-values.mts';

type ModuleBindings = {
  readonly named: Map<string, string>;
  readonly namespaces: Set<string>;
};
export type ImportedBinding = { readonly module: string; readonly name: string };
type MaybeNode = TSESTree.Node | undefined;

const programBindings = new WeakMap<TSESTree.Program, Map<string, ImportedBinding>>();
const DEFAULT = 'default';

function includes(modules: ReadonlySet<string>, name: string | undefined): boolean {
  return name !== undefined && modules.has(name);
}

function loadedModuleCall(node: TSESTree.Node | undefined): string | undefined {
  const target = unwrapped(node);
  if (target?.type === AST_NODE_TYPES.ImportExpression) {
    return stringValue(target.source);
  }
  const isRequire =
    target?.type === AST_NODE_TYPES.CallExpression &&
    target.callee.type === AST_NODE_TYPES.Identifier &&
    target.callee.name === 'require';
  return isRequire ? stringValue(target.arguments[0]) : undefined;
}

function moduleStep(node: TSESTree.Node): TSESTree.Node | undefined {
  const target = unwrapped(node);
  if (target.type === AST_NODE_TYPES.AwaitExpression) {
    return target.argument;
  }
  return target.type === AST_NODE_TYPES.MemberExpression && memberName(target) === DEFAULT
    ? target.object
    : undefined;
}

function loadedModule(node: MaybeNode): string | undefined {
  return loadedModuleCall(chainOf(node, moduleStep).at(-1));
}

function importEqualsModule(statement: TSESTree.Node): string | undefined {
  return statement.type === AST_NODE_TYPES.TSImportEqualsDeclaration &&
    statement.moduleReference.type === AST_NODE_TYPES.TSExternalModuleReference
    ? stringValue(statement.moduleReference.expression)
    : undefined;
}

function addSpecifier(specifier: TSESTree.ImportClause, bindings: ModuleBindings): void {
  const name = importedNameOf(specifier);
  if (name === DEFAULT) {
    bindings.namespaces.add(specifier.local.name);
  } else {
    bindings.named.set(specifier.local.name, name);
  }
}

function importedNameOf(specifier: TSESTree.ImportClause): string {
  if (specifier.type !== AST_NODE_TYPES.ImportSpecifier) {
    return DEFAULT;
  }
  const { imported } = specifier;
  return imported.type === AST_NODE_TYPES.Identifier ? imported.name : imported.value;
}

function addImportBindings(
  statement: TSESTree.ImportDeclaration,
  modules: ReadonlySet<string>,
  bindings: ModuleBindings,
): void {
  if (statement.importKind === 'type' || !modules.has(statement.source.value)) {
    return;
  }
  for (const specifier of statement.specifiers) {
    addSpecifier(specifier, bindings);
  }
}

function addPatternBindings(pattern: TSESTree.ObjectPattern, bindings: ModuleBindings): void {
  for (const property of pattern.properties) {
    const key = staticKey(property);
    if (
      key !== undefined &&
      property.type === AST_NODE_TYPES.Property &&
      property.value.type === AST_NODE_TYPES.Identifier
    ) {
      bindings.named.set(property.value.name, key);
    }
  }
}

function addDeclaratorBindings(
  declarator: TSESTree.VariableDeclarator,
  modules: ReadonlySet<string>,
  bindings: ModuleBindings,
): void {
  if (!includes(modules, loadedModule(declarator.init ?? undefined))) {
    return;
  }
  if (declarator.id.type === AST_NODE_TYPES.Identifier) {
    bindings.namespaces.add(declarator.id.name);
  }
  if (declarator.id.type === AST_NODE_TYPES.ObjectPattern) {
    addPatternBindings(declarator.id, bindings);
  }
}

function addLoadedBindings(
  statement: TSESTree.Node,
  modules: ReadonlySet<string>,
  bindings: ModuleBindings,
): void {
  if (
    statement.type === AST_NODE_TYPES.TSImportEqualsDeclaration &&
    includes(modules, importEqualsModule(statement))
  ) {
    bindings.namespaces.add(statement.id.name);
  }
  const declarations =
    statement.type === AST_NODE_TYPES.VariableDeclaration ? statement.declarations : [];
  for (const declarator of declarations) {
    addDeclaratorBindings(declarator, modules, bindings);
  }
}

function bindingsOf(program: TSESTree.Program, modules: ReadonlySet<string>): ModuleBindings {
  const bindings: ModuleBindings = { named: new Map(), namespaces: new Set() };
  for (const statement of program.body) {
    if (statement.type === AST_NODE_TYPES.ImportDeclaration) {
      addImportBindings(statement, modules, bindings);
    }
    addLoadedBindings(statement, modules, bindings);
  }
  return bindings;
}

function statementModules(statement: TSESTree.Node): (string | undefined)[] {
  if (statement.type === AST_NODE_TYPES.ImportDeclaration) {
    return statement.importKind === 'type' ? [] : [statement.source.value];
  }
  const declarations =
    statement.type === AST_NODE_TYPES.VariableDeclaration ? statement.declarations : [];
  return [
    importEqualsModule(statement),
    ...declarations.map(({ init }) => loadedModule(init ?? undefined)),
  ];
}

function collectedBindings(program: TSESTree.Program): Map<string, ImportedBinding> {
  const modules = new Set(program.body.flatMap(statementModules));
  const found = new Map<string, ImportedBinding>();
  for (const module of [...modules].filter((each) => typeof each === 'string')) {
    const bindings = bindingsOf(program, new Set([module]));
    for (const local of bindings.namespaces) {
      found.set(local, { module, name: DEFAULT });
    }
    for (const [local, name] of bindings.named) {
      found.set(local, { module, name });
    }
  }
  return found;
}

export function importedBindings(program: TSESTree.Program): Map<string, ImportedBinding> {
  return cachedValue(programBindings, program, collectedBindings);
}

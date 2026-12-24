import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { nameOf, variableNamed, type SourceCode } from '../../typed/node-views.mts';

export type ListingScope = { readonly sourceCode: SourceCode };

const { DefinitionType } = TSESLint.Scope;

const FS_MODULES = new Set(['fs', 'node:fs', 'fs/promises', 'node:fs/promises']);
const PATH_MODULES = new Set(['path', 'node:path', 'path/posix', 'node:path/posix']);
const UTF8_ENCODINGS = new Set(['utf8', 'utf-8']);
const ITERATION_METHODS = new Set([
  'map',
  'forEach',
  'filter',
  'flatMap',
  'some',
  'every',
  'find',
  'findLast',
  'endsWith',
  'startsWith',
  'includes',
  'isDirectory',
  'isFile',
  'isSymbolicLink',
  'sort',
  'toSorted',
  'slice',
  'reverse',
  'toReversed',
  'then',
]);

function isUtf8(value: unknown): boolean {
  return typeof value === 'string' && UTF8_ENCODINGS.has(value);
}

type RequireCall = TSESTree.CallExpression & { readonly callee: TSESTree.Identifier };

function isRequireCall(init: TSESTree.Node | null | undefined): init is RequireCall {
  return (
    init?.type === AST_NODE_TYPES.CallExpression &&
    init.callee.type === AST_NODE_TYPES.Identifier &&
    init.callee.name === 'require'
  );
}

function isGlobal(sourceCode: SourceCode, identifier: TSESTree.Identifier): boolean {
  const shadow = variableNamed(sourceCode, identifier);
  return shadow === undefined || shadow.defs.length === 0;
}

function isRequireFrom(
  sourceCode: SourceCode,
  init: TSESTree.Node | null | undefined,
  modules: ReadonlySet<string>,
): boolean {
  if (!isRequireCall(init) || !isGlobal(sourceCode, init.callee)) {
    return false;
  }
  const [argument] = init.arguments;
  return (
    argument?.type === AST_NODE_TYPES.Literal &&
    typeof argument.value === 'string' &&
    modules.has(argument.value)
  );
}

function importedDefinition(
  sourceCode: SourceCode,
  definition: TSESLint.Scope.Definition,
  modules: ReadonlySet<string>,
): boolean {
  if (definition.type === DefinitionType.ImportBinding) {
    return (
      definition.parent.type === AST_NODE_TYPES.ImportDeclaration &&
      modules.has(definition.parent.source.value)
    );
  }
  return (
    definition.type === DefinitionType.Variable &&
    isRequireFrom(sourceCode, definition.node.init, modules)
  );
}

function stableImportReference(reference: TSESLint.Scope.Reference): boolean {
  if (reference.isWrite()) {
    return reference.init === true;
  }
  const node = reference.identifier;
  const member = node.parent;
  if (member.type !== AST_NODE_TYPES.MemberExpression || member.object !== node) {
    return false;
  }
  const owner = member.parent;
  return (
    !(owner.type === AST_NODE_TYPES.AssignmentExpression && owner.left === member) &&
    owner.type !== AST_NODE_TYPES.UpdateExpression &&
    owner.type !== AST_NODE_TYPES.UnaryExpression
  );
}

function soleDefinition(
  variable: TSESLint.Scope.Variable | undefined,
): TSESLint.Scope.Definition | undefined {
  return variable?.defs.length === 1 ? variable.defs[0] : undefined;
}

function isModuleCall(
  scope: ListingScope,
  call: TSESTree.CallExpression,
  modules: ReadonlySet<string>,
): boolean {
  const callee = call.callee;
  const identifier = callee.type === AST_NODE_TYPES.MemberExpression ? callee.object : callee;
  if (identifier.type !== AST_NODE_TYPES.Identifier) {
    return false;
  }
  const variable = variableNamed(scope.sourceCode, identifier);
  const definition = soleDefinition(variable);
  return (
    variable !== undefined &&
    definition !== undefined &&
    variable.references.every((reference) =>
      callee.type === AST_NODE_TYPES.Identifier
        ? !reference.isWrite() || reference.init === true
        : stableImportReference(reference),
    ) &&
    importedDefinition(scope.sourceCode, definition, modules)
  );
}

export function isFsListing(scope: ListingScope, call: TSESTree.CallExpression): boolean {
  return isModuleCall(scope, call, FS_MODULES);
}

export function isPathBuilder(scope: ListingScope, call: TSESTree.CallExpression): boolean {
  return isModuleCall(scope, call, PATH_MODULES);
}

export function usesOrdinaryEncoding(call: TSESTree.CallExpression): boolean {
  const option = call.arguments[1];
  if (option === undefined) {
    return true;
  }
  if (option.type === AST_NODE_TYPES.Literal) {
    return isUtf8(option.value);
  }
  if (option.type !== AST_NODE_TYPES.ObjectExpression) {
    return false;
  }
  return option.properties.every(
    (property) =>
      property.type === AST_NODE_TYPES.Property &&
      !property.computed &&
      property.kind === 'init' &&
      !property.method &&
      ((property.key.type === AST_NODE_TYPES.Identifier
        ? property.key.name
        : property.key.value) !== 'encoding' ||
        (property.value.type === AST_NODE_TYPES.Literal && isUtf8(property.value.value))),
  );
}

function staticKey(member: TSESTree.MemberExpression): unknown {
  if (!member.computed) {
    return nameOf(member.property);
  }
  return member.property.type === AST_NODE_TYPES.Literal ? member.property.value : undefined;
}

function safeMemberReference(member: TSESTree.MemberExpression): boolean {
  const owner = member.parent;
  if (owner.type === AST_NODE_TYPES.AssignmentExpression && owner.left === member) {
    return false;
  }
  if (
    owner.type === AST_NODE_TYPES.UpdateExpression ||
    owner.type === AST_NODE_TYPES.UnaryExpression
  ) {
    return false;
  }
  if (owner.type !== AST_NODE_TYPES.CallExpression || owner.callee !== member) {
    return true;
  }
  const method = staticKey(member);
  return typeof method === 'string' && ITERATION_METHODS.has(method);
}

export function hasUnsafeObjectReferences(variable: TSESLint.Scope.Variable): boolean {
  return variable.references.some((reference) => {
    if (reference.init) {
      return false;
    }
    const node = reference.identifier;
    const parent = node.parent;
    if (parent.type === AST_NODE_TYPES.MemberExpression && parent.object === node) {
      return !safeMemberReference(parent);
    }
    return (
      parent.type !== AST_NODE_TYPES.ForOfStatement &&
      parent.type !== AST_NODE_TYPES.AwaitExpression
    );
  });
}

export function safeIterationCallback(sourceCode: SourceCode, callback: TSESTree.Node): boolean {
  if (
    callback.type !== AST_NODE_TYPES.ArrowFunctionExpression &&
    callback.type !== AST_NODE_TYPES.FunctionExpression
  ) {
    return false;
  }
  if (callback.params.length > 2) {
    return false;
  }
  return callback.params.every((identifier) => {
    if (identifier.type !== AST_NODE_TYPES.Identifier) {
      return false;
    }
    const variable = variableNamed(sourceCode, identifier);
    return variable !== undefined && !hasUnsafeObjectReferences(variable);
  });
}

function isTextLiteral(node: TSESTree.Node | null): boolean {
  return node?.type === AST_NODE_TYPES.Literal && typeof node.value === 'string';
}

function isIteratingCall(member: TSESTree.MemberExpression): boolean {
  return (
    member.parent.type === AST_NODE_TYPES.CallExpression &&
    member.parent.callee === member &&
    !member.computed &&
    ITERATION_METHODS.has(String(nameOf(member.property)))
  );
}

function isIteration({ identifier }: TSESLint.Scope.Reference): boolean {
  const parent = identifier.parent;
  if (parent?.type === AST_NODE_TYPES.ForOfStatement) {
    return parent.right === identifier;
  }
  return (
    parent?.type === AST_NODE_TYPES.MemberExpression &&
    parent.object === identifier &&
    isIteratingCall(parent)
  );
}

function isFixedConst(definition: TSESLint.Scope.Definitions.VariableDefinition): boolean {
  return (
    definition.parent.kind === 'const' &&
    definition.parent.parent.type !== AST_NODE_TYPES.ExportNamedDeclaration
  );
}

function isOnlyIterated(variable: TSESLint.Scope.Variable): boolean {
  return variable.references.every(
    (reference) => reference.init === true || isIteration(reference),
  );
}

function constantInitializer(
  sourceCode: SourceCode,
  identifier: TSESTree.Identifier,
): TSESTree.Node | undefined {
  const variable = variableNamed(sourceCode, identifier);
  const definition = soleDefinition(variable);
  if (variable === undefined || definition?.type !== DefinitionType.Variable) {
    return undefined;
  }
  const constant = isFixedConst(definition) && isOnlyIterated(variable);
  return constant ? (definition.node.init ?? undefined) : undefined;
}

export function isTextList(sourceCode: SourceCode, expression: TSESTree.Node): boolean {
  const bound =
    expression.type === AST_NODE_TYPES.Identifier
      ? constantInitializer(sourceCode, expression)
      : expression;
  const list = bound?.type === AST_NODE_TYPES.TSAsExpression ? bound.expression : bound;
  return list?.type === AST_NODE_TYPES.ArrayExpression && list.elements.every(isTextLiteral);
}

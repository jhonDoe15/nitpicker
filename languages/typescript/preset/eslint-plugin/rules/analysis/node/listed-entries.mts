import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { nameOf } from '../../typed/node-views.mts';
import { variableNamed } from '../ancestry/ancestry.mts';
import { importedCalleeName, type ModuleBindings } from '../subprocess-calls.mts';
import {
  helperDirectory,
  inner,
  isEmptyArray,
  throughHelpers,
  type DirectoryOf,
} from './listing/helper-listings.mts';
import {
  hasUnsafeObjectReferences,
  isFsListing,
  isTextList,
  safeIterationCallback,
  usesOrdinaryEncoding,
  type ListingScope,
} from './listed-entry-sources.mts';
import { isUnreassigned, sameKey, stableKey } from './listed/entry-keys.mts';

type Scope = ListingScope & { readonly fs: ModuleBindings };
type Step = {
  readonly next?: TSESTree.Node | undefined;
  readonly directory?: TSESTree.Node | undefined;
};
type Entry = { readonly variable: TSESLint.Scope.Variable; readonly collection: TSESTree.Node };

const { DefinitionType } = TSESLint.Scope;

const LISTING_FUNCTIONS = new Set(['readdir', 'readdirSync', 'opendir', 'opendirSync']);
const FILTER = 'filter';
const ORDER_KEEPING_CALLBACKS = [FILTER, 'sort', 'toSorted'];
const KEEPING_METHODS = new Set([...ORDER_KEEPING_CALLBACKS, 'slice', 'reverse', 'toReversed']);
const ENTRY_CALLBACK_PARAMETERS = 3;
const ITERATING_METHODS = new Set([
  'map',
  'forEach',
  FILTER,
  'flatMap',
  'some',
  'every',
  'find',
  'findLast',
]);
const MAX_STEPS = 20;
const ENTRY_DIRECTORIES = new Set(['parentPath', 'path']);

function soleDefinitionOf(
  variable: TSESLint.Scope.Variable | undefined,
): TSESLint.Scope.Definition | undefined {
  return variable?.defs.length === 1 ? variable.defs[0] : undefined;
}

function singleBinding(
  sourceCode: ListingScope['sourceCode'],
  identifier: TSESTree.Identifier,
): TSESTree.Expression | undefined {
  const variable = variableNamed(sourceCode, identifier);
  const definition = soleDefinitionOf(variable);
  if (variable === undefined || definition?.type !== DefinitionType.Variable) {
    return undefined;
  }
  const writes = variable.references.filter((reference) => reference.isWrite());
  const initialized = writes.length === 1 && !hasUnsafeObjectReferences(variable);
  return initialized ? (definition.node.init ?? undefined) : undefined;
}

function memberCallWith(callback: TSESTree.Node): TSESTree.MemberExpression | undefined {
  const call = callback.parent;
  if (
    call?.type !== AST_NODE_TYPES.CallExpression ||
    call.arguments[0] !== callback ||
    call.callee.type !== AST_NODE_TYPES.MemberExpression ||
    call.callee.computed
  ) {
    return undefined;
  }
  return call.callee;
}

function parameterCallback(
  definition: TSESLint.Scope.Definition | undefined,
): TSESTree.Node | undefined {
  return definition?.type === DefinitionType.Parameter &&
    definition.node.params[0] === definition.name
    ? definition.node
    : undefined;
}

function thenSource(
  sourceCode: ListingScope['sourceCode'],
  identifier: TSESTree.Identifier,
): TSESTree.Expression | undefined {
  const variable = variableNamed(sourceCode, identifier);
  const callback = parameterCallback(variable?.defs.at(0));
  const callee = callback && memberCallWith(callback);
  if (variable === undefined || callee === undefined || nameOf(callee.property) !== 'then') {
    return undefined;
  }
  return hasUnsafeObjectReferences(variable) ? undefined : callee.object;
}

function branchStep(node: TSESTree.ConditionalExpression): Step {
  if (isEmptyArray(inner(node.alternate))) {
    return { next: node.consequent };
  }
  return { next: isEmptyArray(inner(node.consequent)) ? node.alternate : undefined };
}

function identifierStep(scope: Scope, node: TSESTree.Identifier): Step {
  const awaited = thenSource(scope.sourceCode, node);
  return { next: awaited ?? singleBinding(scope.sourceCode, node) };
}

function isListing(scope: Scope, node: TSESTree.CallExpression): boolean {
  const listing = importedCalleeName(node.callee, scope.fs);
  return (
    listing !== undefined &&
    LISTING_FUNCTIONS.has(listing) &&
    isFsListing(scope, node) &&
    usesOrdinaryEncoding(node)
  );
}

function keptStep(scope: Scope, node: TSESTree.CallExpression): Step {
  const { callee } = node;
  if (callee.type !== AST_NODE_TYPES.MemberExpression || callee.computed) {
    return {};
  }
  const method = nameOf(callee.property);
  if (method === undefined || !KEEPING_METHODS.has(method)) {
    return {};
  }
  const callback = node.arguments[0];
  const safeCallback =
    callback === undefined ||
    !ORDER_KEEPING_CALLBACKS.includes(method) ||
    safeIterationCallback(scope.sourceCode, callback);
  return { next: safeCallback ? callee.object : undefined };
}

function callStep(scope: Scope, node: TSESTree.CallExpression, inHelper: DirectoryOf): Step {
  if (isListing(scope, node)) {
    return { directory: node.arguments[0] };
  }
  return node.callee.type === AST_NODE_TYPES.Identifier
    ? { directory: helperDirectory(scope, node, inHelper) }
    : keptStep(scope, node);
}

function listingStep(scope: Scope, expression: TSESTree.Node, inHelper: DirectoryOf): Step {
  const node = inner(expression);
  if (node.type === AST_NODE_TYPES.Identifier) {
    return identifierStep(scope, node);
  }
  if (node.type === AST_NODE_TYPES.ConditionalExpression) {
    return branchStep(node);
  }
  return node.type === AST_NODE_TYPES.CallExpression ? callStep(scope, node, inHelper) : {};
}

function followedDirectory(
  scope: Scope,
  expression: TSESTree.Node,
  inHelper: DirectoryOf,
): TSESTree.Node | undefined {
  const chain = [expression];
  for (const current of chain) {
    if (chain.length > MAX_STEPS) {
      return undefined;
    }
    const { directory, next } = listingStep(scope, current, inHelper);
    if (next === undefined) {
      return directory;
    }
    chain.push(next);
  }
  return undefined;
}

function listedDirectoryOf(scope: Scope, expression: TSESTree.Node): TSESTree.Node | undefined {
  return throughHelpers((listing, inHelper) => followedDirectory(scope, listing, inHelper))(
    expression,
  );
}

function loopSource(
  definition: TSESLint.Scope.Definitions.VariableDefinition,
): TSESTree.Node | undefined {
  const declaration = definition.parent;
  const loop = declaration.parent;
  const iterates = loop.type === AST_NODE_TYPES.ForOfStatement && loop.left === declaration;
  return iterates ? loop.right : undefined;
}

function callbackSource(
  definition: TSESLint.Scope.Definitions.ParameterDefinition,
): TSESTree.Node | undefined {
  const callback = definition.node;
  const callee = memberCallWith(callback);
  if (callee === undefined) {
    return undefined;
  }
  const method = nameOf(callee.property);
  const iterates =
    callback.params[0] === definition.name &&
    method !== undefined &&
    ITERATING_METHODS.has(method) &&
    callback.params.length < ENTRY_CALLBACK_PARAMETERS;
  return iterates ? callee.object : undefined;
}

function iteratedCollection(definition: TSESLint.Scope.Definition): TSESTree.Node | undefined {
  if (definition.type === DefinitionType.Variable) {
    return loopSource(definition);
  }
  return definition.type === DefinitionType.Parameter ? callbackSource(definition) : undefined;
}

function entryIdentifier(segment: TSESTree.Node): TSESTree.Identifier | undefined {
  const node = inner(segment);
  if (node.type === AST_NODE_TYPES.Identifier) {
    return node;
  }
  const isName =
    node.type === AST_NODE_TYPES.MemberExpression &&
    !node.computed &&
    node.object.type === AST_NODE_TYPES.Identifier &&
    nameOf(node.property) === 'name';
  return isName && node.object.type === AST_NODE_TYPES.Identifier ? node.object : undefined;
}

function isReadableEntry(segment: TSESTree.Node, variable: TSESLint.Scope.Variable): boolean {
  return (
    isUnreassigned(variable) &&
    !(
      inner(segment).type === AST_NODE_TYPES.MemberExpression && hasUnsafeObjectReferences(variable)
    )
  );
}

function entryBinding(scope: Scope, segment: TSESTree.Node): Entry | undefined {
  const identifier = entryIdentifier(segment);
  const variable =
    identifier === undefined ? undefined : variableNamed(scope.sourceCode, identifier);
  const definition = soleDefinitionOf(variable);
  if (variable === undefined || definition === undefined || !isReadableEntry(segment, variable)) {
    return undefined;
  }
  const collection = iteratedCollection(definition);
  return collection === undefined ? undefined : { variable, collection };
}

function isEntryProperty(scope: Scope, base: TSESTree.Node, entry: Entry): boolean {
  const node = inner(base);
  return (
    node.type === AST_NODE_TYPES.MemberExpression &&
    !node.computed &&
    ENTRY_DIRECTORIES.has(node.property.name) &&
    node.object.type === AST_NODE_TYPES.Identifier &&
    variableNamed(scope.sourceCode, node.object) === entry.variable
  );
}

export function isEntryOfListedBase(
  scope: Scope,
  base: TSESTree.Node | undefined,
  segment: TSESTree.Node,
): boolean {
  const entry = base === undefined ? undefined : entryBinding(scope, segment);
  const directory = entry === undefined ? undefined : listedDirectoryOf(scope, entry.collection);
  if (base === undefined || entry === undefined || directory === undefined) {
    return false;
  }
  return (
    (isEntryProperty(scope, base, entry) &&
      inner(segment).type === AST_NODE_TYPES.MemberExpression) ||
    sameKey(stableKey(scope, directory), stableKey(scope, base))
  );
}

export function isListedConstant(scope: Scope, segment: TSESTree.Node): boolean {
  const entry =
    inner(segment).type === AST_NODE_TYPES.Identifier ? entryBinding(scope, segment) : undefined;
  return entry !== undefined && isTextList(scope.sourceCode, entry.collection);
}

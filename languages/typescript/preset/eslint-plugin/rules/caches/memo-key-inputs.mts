import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { unwrapped } from '../security/security-values.mts';
import { memberRoot, nodeChildren, type SourceCode } from '../typed/node-views.mts';
import { ancestorsOf } from '../analysis/ancestry/ancestry.mts';
import { depthFirst } from '../../../../../../shared/traversal.mts';
import {
  enclosingFunction,
  isCalleeUse,
  isAuthName,
  reachedVariables,
  scopeContains,
  variableOf,
  type Variable,
} from './scope-names.mts';
import type { FunctionNode } from '../typed/syntax-views.mts';
import { receiverText, storesUnder, type MethodCall, type StoreCall } from './memo/cache-calls.mts';
import { isChangedEntry, isComputed } from './memo/changed-entry.mts';

export type MissingInput = { readonly call: TSESTree.CallExpression; readonly names: string[] };

const { DefinitionType, ScopeType } = TSESLint.Scope;
const IGNORED_NAMES = /^(logger|log|signal|abortSignal|ctx|context|ct|cancellationToken)$/i;
const IGNORED_TYPES = /\b(Logger|AbortSignal|Context|CancellationToken)\b/;
const LOG_ROOTS = new Set(['log', 'logger', 'console']);

function isJoinOrStringify(callee: TSESTree.Node): boolean {
  if (
    callee.type !== AST_NODE_TYPES.MemberExpression ||
    callee.property.type !== AST_NODE_TYPES.Identifier
  ) {
    return false;
  }
  const joined =
    callee.property.name === 'join' && callee.object.type === AST_NODE_TYPES.ArrayExpression;
  const stringified =
    callee.property.name === 'stringify' &&
    callee.object.type === AST_NODE_TYPES.Identifier &&
    callee.object.name === 'JSON';
  return joined || stringified;
}

function isKeyBuilder(node: TSESTree.Node): boolean {
  const value = unwrapped(node);
  if (value.type === AST_NODE_TYPES.TemplateLiteral) {
    return value.expressions.length > 0;
  }
  if (value.type === AST_NODE_TYPES.BinaryExpression) {
    return value.operator === '+';
  }
  return value.type === AST_NODE_TYPES.CallExpression && isJoinOrStringify(value.callee);
}

function callRootName(call: TSESTree.CallExpression): string | undefined {
  const root = memberRoot(call.callee);
  return root.type === AST_NODE_TYPES.Identifier ? root.name : undefined;
}

function isLogCall(call: TSESTree.CallExpression): boolean {
  const name = callRootName(call);
  const { callee } = call;
  const logProperty =
    callee.type === AST_NODE_TYPES.MemberExpression &&
    callee.object.type === AST_NODE_TYPES.MemberExpression &&
    callee.object.property.type === AST_NODE_TYPES.Identifier &&
    LOG_ROOTS.has(callee.object.property.name);
  return (name !== undefined && LOG_ROOTS.has(name)) || logProperty;
}

function isLogged(identifier: TSESTree.Identifier): boolean {
  return ancestorsOf(identifier).some(
    (node) => node.type === AST_NODE_TYPES.CallExpression && isLogCall(node),
  );
}

function parameterVariables(scope: TSESLint.Scope.Scope): Set<Variable> {
  return new Set(
    scope.variables.filter(
      (variable) =>
        variable.name !== 'arguments' &&
        variable.defs.some((entry) => entry.type === DefinitionType.Parameter),
    ),
  );
}

function ignoredParameter(variable: Variable, sourceCode: SourceCode): boolean {
  if (IGNORED_NAMES.test(variable.name) || isAuthName(variable.name)) {
    return true;
  }
  return variable.identifiers.some(
    (identifier) =>
      identifier.typeAnnotation !== undefined &&
      IGNORED_TYPES.test(sourceCode.getText(identifier.typeAnnotation)),
  );
}

function isKeyDeclarator(node: TSESTree.VariableDeclarator): boolean {
  return (
    node.parent.kind === 'const' &&
    node.id.type === AST_NODE_TYPES.Identifier &&
    node.init !== null &&
    isKeyBuilder(node.init)
  );
}

function outlivesCall(
  sourceCode: SourceCode,
  call: MethodCall,
  scope: TSESLint.Scope.Scope,
): boolean {
  const start = call.callee.object;
  const shared = start.type === AST_NODE_TYPES.MemberExpression;
  const root = memberRoot(start);
  if (root.type === AST_NODE_TYPES.ThisExpression) {
    return shared;
  }
  const variable =
    root.type === AST_NODE_TYPES.Identifier ? variableOf(sourceCode, root) : undefined;
  if (variable === undefined) {
    return false;
  }
  if (!scopeContains(scope, variable.scope)) {
    return true;
  }
  const isParameter = variable.defs.some(
    (definition) => definition.type === DefinitionType.Parameter,
  );
  return (
    !isParameter &&
    variable.references.some((reference) => readsOuterCache(sourceCode, reference, scope))
  );
}

function readsOuterCache(
  sourceCode: SourceCode,
  reference: TSESLint.Scope.Reference,
  scope: TSESLint.Scope.Scope,
): boolean {
  const written = reference.writeExpr;
  return (
    written !== null &&
    written !== undefined &&
    [...depthFirst<TSESTree.Node>(written, nodeChildren)].some((node) => {
      const outer =
        node.type === AST_NODE_TYPES.Identifier ? variableOf(sourceCode, node) : undefined;
      return (
        outer !== undefined &&
        outer.scope.type !== ScopeType.global &&
        !scopeContains(scope, outer.scope) &&
        outer.defs.every((definition) => definition.type !== DefinitionType.ImportBinding)
      );
    })
  );
}

function returnsCached(
  sourceCode: SourceCode,
  fn: FunctionNode,
  readers: readonly TSESTree.CallExpression[],
): boolean {
  function isReader(node: TSESTree.Node): boolean {
    return node.type === AST_NODE_TYPES.CallExpression && readers.includes(node);
  }
  function readsCache(node: TSESTree.Node): boolean {
    if (isReader(node)) {
      return true;
    }
    const variable =
      node.type === AST_NODE_TYPES.Identifier ? variableOf(sourceCode, node) : undefined;
    return (
      variable?.references.some(
        (reference) =>
          reference.writeExpr !== null &&
          reference.writeExpr !== undefined &&
          [...depthFirst<TSESTree.Node>(reference.writeExpr, nodeChildren)].some(isReader),
      ) === true
    );
  }
  const returned = [...depthFirst<TSESTree.Node>(fn.body, nodeChildren)].filter(
    (node) => node.type === AST_NODE_TYPES.ReturnStatement && node.argument !== null,
  );
  return returned.some((statement) =>
    [...depthFirst<TSESTree.Node>(statement, nodeChildren)].some(readsCache),
  );
}

type Stores = { readonly store: StoreCall; readonly others: readonly StoreCall[] };
type CacheContext = {
  readonly sourceCode: SourceCode;
  readonly fn: FunctionNode;
  readonly scope: TSESLint.Scope.Scope;
  readonly parameters: ReadonlySet<Variable>;
};

function isClearedInFile(sourceCode: SourceCode, receiver: string): boolean {
  return [...depthFirst<TSESTree.Node>(sourceCode.ast, nodeChildren)].some(
    (node) =>
      node.type === AST_NODE_TYPES.CallExpression &&
      node.callee.type === AST_NODE_TYPES.MemberExpression &&
      node.callee.property.type === AST_NODE_TYPES.Identifier &&
      node.callee.property.name === 'clear' &&
      sourceCode.getText(node.callee.object) === receiver,
  );
}

function isItemOfEntry(
  context: CacheContext,
  { store, others }: Stores,
  inputs: Parameters<typeof isChangedEntry>[2],
): boolean {
  return (
    isChangedEntry(context, store, inputs) ||
    (!isComputed(context, inputs, store.value) &&
      others.some((other) => isChangedEntry(context, other, inputs)))
  );
}

function missingFor(context: CacheContext, stores: Stores): MissingInput | undefined {
  const { store } = stores;
  const { sourceCode, fn, scope, parameters } = context;
  const { setter, readers } = store;
  if (!(outlivesCall(sourceCode, setter, scope) && returnsCached(sourceCode, fn, readers))) {
    return undefined;
  }
  const keyInputs = new Set(
    store.keys.flatMap((key) => [...reachedVariables(sourceCode, key, scope).keys()]),
  );
  const missing = [...reachedVariables(sourceCode, store.value, scope)]
    .filter(([input]) => parameters.has(input) && !keyInputs.has(input))
    .filter(([input]) => !ignoredParameter(input, sourceCode))
    .filter(([, uses]) => uses.some((use) => !(isCalleeUse(use) || isLogged(use))))
    .map(([input]) => input);
  const isSilent =
    missing.length === 0 ||
    isClearedInFile(sourceCode, receiverText(sourceCode, setter)) ||
    isItemOfEntry(context, stores, { missing: new Set(missing), inKey: keyInputs });
  return isSilent ? undefined : { call: setter, names: missing.map(({ name }) => name) };
}

export function missingInputs(
  sourceCode: SourceCode,
  declarator: TSESTree.VariableDeclarator,
): MissingInput[] {
  const fn: FunctionNode | undefined = enclosingFunction(declarator);
  const [variable] = sourceCode.getDeclaredVariables(declarator);
  if (!isKeyDeclarator(declarator) || fn === undefined || variable === undefined) {
    return [];
  }
  const scope = sourceCode.getScope(fn);
  const context = { sourceCode, fn, scope, parameters: parameterVariables(scope) };
  const stores = storesUnder(sourceCode, variable);
  return stores.flatMap((store) => {
    const receiver = receiverText(sourceCode, store.setter);
    const others = stores.filter(
      (other) => other !== store && receiverText(sourceCode, other.setter) === receiver,
    );
    const found = missingFor(context, { store, others });
    return found === undefined ? [] : [found];
  });
}
